//! Opt-in local engine bridge. Requests execute on the host thread, never here.
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    fs,
    io::{self, BufRead, BufReader, Read, Write},
    net::{SocketAddr, TcpListener, TcpStream},
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

pub const MAX_MESSAGE: u64 = 1_048_576;
pub const PROTOCOL: &str = "2025-11-25";

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Endpoint {
    pub version: u32,
    pub pid: u32,
    pub address: SocketAddr,
    pub token: String,
    pub writable: bool,
}
pub struct Pending {
    pub tool: String,
    pub arguments: Value,
    reply: mpsc::SyncSender<Value>,
    deadline: Instant,
}
impl Pending {
    pub fn respond(self, result: Result<Value, String>) {
        let result = result.and_then(|value| {
            if serde_json::to_vec(&value).map_err(|e| e.to_string())?.len()
                > (MAX_MESSAGE as usize / 3)
            {
                Err("Resultado excede o limite; use consultas mais específicas".into())
            } else {
                Ok(value)
            }
        });
        let response = match result {
            Ok(value) => json!({"ok": true, "value": value}),
            Err(error) => json!({"ok": false, "error": error}),
        };
        let _ = self.reply.send(response);
    }
}
pub struct Bridge {
    pub endpoint: Endpoint,
    requests: Mutex<mpsc::Receiver<Pending>>,
    path: PathBuf,
    stop: Arc<AtomicBool>,
}
impl Bridge {
    pub fn listen(project: &Path, writable: bool) -> io::Result<Self> {
        let listener = TcpListener::bind(("127.0.0.1", 0))?;
        listener.set_nonblocking(true)?;
        let mut entropy = [0u8; 32];
        getrandom::fill(&mut entropy).map_err(|e| io::Error::other(e.to_string()))?;
        let endpoint = Endpoint {
            version: 1,
            pid: std::process::id(),
            address: listener.local_addr()?,
            token: entropy.iter().map(|b| format!("{b:02x}")).collect(),
            writable,
        };
        let directory = project.join(".tdark/mcp");
        fs::create_dir_all(&directory)?;
        let path = directory.join(format!("{}.json", endpoint.pid));
        fs::write(&path, serde_json::to_vec(&endpoint)?)?;
        let (sender, requests) = mpsc::sync_channel(16);
        let stop = Arc::new(AtomicBool::new(false));
        let stopping = stop.clone();
        let expected = endpoint.clone();
        thread::Builder::new()
            .name("tdark-automation".into())
            .spawn(move || {
                while !stopping.load(Ordering::Relaxed) {
                    match listener.accept() {
                        Ok((mut stream, _)) => {
                            let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
                            let _ = stream.set_write_timeout(Some(Duration::from_secs(2)));
                            let response = handle_connection(&mut stream, &expected, &sender);
                            if let Ok(bytes) = serde_json::to_vec(&response) {
                                let _ = stream.write_all(&bytes);
                                let _ = stream.write_all(b"\n");
                            }
                        }
                        Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                            thread::sleep(Duration::from_millis(10))
                        }
                        Err(_) => break,
                    }
                }
            })?;
        Ok(Self {
            endpoint,
            requests: Mutex::new(requests),
            path,
            stop,
        })
    }
    pub fn next(&self) -> Option<Pending> {
        while let Ok(request) = self.requests.lock().ok()?.try_recv() {
            if Instant::now() < request.deadline {
                return Some(request);
            }
        }
        None
    }
}
impl Drop for Bridge {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        let _ = fs::remove_file(&self.path);
    }
}
fn read_message(reader: &mut impl BufRead) -> io::Result<Option<Vec<u8>>> {
    let mut bytes = Vec::new();
    let count = reader.take(MAX_MESSAGE + 1).read_until(b'\n', &mut bytes)?;
    if count == 0 {
        return Ok(None);
    }
    if bytes.len() as u64 > MAX_MESSAGE || bytes.last() != Some(&b'\n') {
        return Err(io::Error::other("Mensagem incompleta ou maior que 1 MiB"));
    }
    Ok(Some(bytes))
}
fn handle_connection(
    stream: &mut TcpStream,
    endpoint: &Endpoint,
    sender: &mpsc::SyncSender<Pending>,
) -> Value {
    let result = (|| -> Result<Value, String> {
        let bytes = read_message(&mut BufReader::new(stream))
            .map_err(|e| e.to_string())?
            .ok_or("Mensagem ausente")?;
        let request: Value = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
        if request.get("token").and_then(Value::as_str) != Some(&endpoint.token) {
            return Err("Autenticação local recusada".into());
        }
        let tool = request
            .get("tool")
            .and_then(Value::as_str)
            .ok_or("Ferramenta ausente")?;
        let arguments = request
            .get("arguments")
            .cloned()
            .unwrap_or_else(|| json!({}));
        validate_arguments(tool, &arguments, endpoint.writable)?;
        let (reply, receiver) = mpsc::sync_channel(1);
        sender
            .try_send(Pending {
                tool: tool.into(),
                arguments,
                reply,
                deadline: Instant::now() + Duration::from_secs(3),
            })
            .map_err(|_| "Engine ocupada")?;
        receiver
            .recv_timeout(Duration::from_secs(4))
            .map_err(|_| "Engine não respondeu em 4 segundos".into())
    })();
    result.unwrap_or_else(|error| json!({"ok": false, "error": error}))
}
fn validate_arguments(tool: &str, arguments: &Value, writable: bool) -> Result<(), String> {
    let spec = tools(writable)
        .into_iter()
        .find(|s| s["name"] == tool)
        .ok_or("Ferramenta indisponível nesta sessão")?;
    let object = arguments
        .as_object()
        .ok_or("Argumentos devem ser um objeto")?;
    let schema = &spec["inputSchema"];
    for required in schema["required"].as_array().unwrap() {
        if !object.contains_key(required.as_str().unwrap()) {
            return Err(format!("Campo obrigatório: {required}"));
        }
    }
    for (key, value) in object {
        let field = schema["properties"]
            .get(key)
            .ok_or_else(|| format!("Campo desconhecido: {key}"))?;
        let valid = match field["type"].as_str().unwrap_or("") {
            "integer" => value.as_u64().is_some_and(|n| {
                n >= field["minimum"].as_u64().unwrap_or(0)
                    && n <= field["maximum"].as_u64().unwrap_or(u64::MAX)
            }),
            "string" => value.as_str().is_some_and(|_| {
                field["enum"]
                    .as_array()
                    .is_none_or(|items| items.contains(value))
            }),
            "array" => value.as_array().is_some_and(|a| {
                a.len() == 3 && a.iter().all(|v| v.as_f64().is_some_and(f64::is_finite))
            }),
            _ => false,
        };
        if !valid {
            return Err(format!("Valor inválido: {key}"));
        }
    }
    Ok(())
}
pub fn discover(project: &Path, pid: Option<u32>) -> io::Result<Endpoint> {
    let mut found = vec![];
    for entry in fs::read_dir(project.join(".tdark/mcp"))? {
        let path = entry?.path();
        if path.extension().is_some_and(|ext| ext == "json") {
            let Ok(endpoint) = serde_json::from_slice::<Endpoint>(&fs::read(path)?) else {
                continue;
            };
            if pid.is_none_or(|pid| pid == endpoint.pid)
                && endpoint.address.ip().is_loopback()
                && TcpStream::connect_timeout(&endpoint.address, Duration::from_millis(150)).is_ok()
            {
                found.push(endpoint);
            }
        }
    }
    if found.len() != 1 {
        return Err(io::Error::other(
            "Informe --pid: é necessária exatamente uma sessão MCP ativa do projeto",
        ));
    }
    Ok(found.remove(0))
}
pub fn call(endpoint: &Endpoint, tool: &str, arguments: Value) -> io::Result<Value> {
    if endpoint.version != 1 || !endpoint.address.ip().is_loopback() {
        return Err(io::Error::other("Endpoint local inválido"));
    }
    let mut stream = TcpStream::connect_timeout(&endpoint.address, Duration::from_secs(2))?;
    stream.set_read_timeout(Some(Duration::from_secs(6)))?;
    stream.set_write_timeout(Some(Duration::from_secs(2)))?;
    serde_json::to_writer(
        &mut stream,
        &json!({"token": endpoint.token, "tool": tool, "arguments": arguments}),
    )?;
    stream.write_all(b"\n")?;
    let bytes = read_message(&mut BufReader::new(stream))?
        .ok_or_else(|| io::Error::other("Engine desconectada"))?;
    Ok(serde_json::from_slice(&bytes)?)
}
pub fn tools(writable: bool) -> Vec<Value> {
    let mut specs = vec![
        (
            "engine_status",
            "Estado, capacidades e métricas reais resumidas.",
            json!({}),
        ),
        (
            "scene_entities",
            "Hierarquia paginada, sem geometria ou texturas.",
            json!({"offset":{"type":"integer","minimum":0},"limit":{"type":"integer","minimum":1,"maximum":100}}),
        ),
        (
            "scene_entity",
            "Componentes de uma entidade por ID; sem dados volumosos.",
            json!({"id":{"type":"integer","minimum":0}}),
        ),
        (
            "console_tail",
            "Últimas mensagens do console.",
            json!({"limit":{"type":"integer","minimum":1,"maximum":100}}),
        ),
    ];
    if writable {
        specs.extend([
            ("play_control", "Iniciar, pausar, continuar ou parar Play no editor.", json!({"action":{"type":"string","enum":["start","pause","resume","stop"]}})),
            ("scene_transform", "Editar posição, rotação em graus ou escala; com undo, sem salvar em disco.", json!({"id":{"type":"integer","minimum":0},"position":{"type":"array","items":{"type":"number"},"minItems":3,"maxItems":3},"rotation":{"type":"array","items":{"type":"number"},"minItems":3,"maxItems":3},"scale":{"type":"array","items":{"type":"number"},"minItems":3,"maxItems":3}})),
        ]);
    }
    specs.into_iter().map(|(name, description, properties)| {
        let required = match name { "scene_entity" | "scene_transform" => vec!["id"], "play_control" => vec!["action"], _ => vec![] };
        json!({"name":name,"description":description,"inputSchema":{"type":"object","properties":properties,"required":required,"additionalProperties":false},"annotations":{"readOnlyHint":!matches!(name,"play_control"|"scene_transform"),"destructiveHint":false,"openWorldHint":false}})
    }).collect()
}
/// MCP stdio: stdout contains JSON-RPC only. The engine never owns client stdin.
pub fn serve(endpoint: &Endpoint, input: impl BufRead, mut output: impl Write) -> io::Result<()> {
    let mut input = input;
    let mut initialized = false;
    while let Some(bytes) = read_message(&mut input)? {
        let request: Value = match serde_json::from_slice(&bytes) {
            Ok(value) => value,
            Err(_) => {
                writeln!(
                    output,
                    "{}",
                    json!({"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":"JSON inválido"}})
                )?;
                output.flush()?;
                continue;
            }
        };
        let Some(id) = request.get("id") else {
            continue;
        };
        if request["jsonrpc"] != "2.0"
            || !(id.is_string() || id.as_i64().is_some() || id.as_u64().is_some())
            || !request["method"].is_string()
        {
            writeln!(
                output,
                "{}",
                json!({"jsonrpc":"2.0","id":null,"error":{"code":-32600,"message":"Requisição JSON-RPC inválida"}})
            )?;
            output.flush()?;
            continue;
        }
        let method = request["method"].as_str().unwrap_or("");
        if initialized && method == "tools/call" {
            let name = request["params"]["name"].as_str().unwrap_or("");
            let args = request["params"]
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));
            if let Err(message) = validate_arguments(name, &args, endpoint.writable) {
                writeln!(
                    output,
                    "{}",
                    json!({"jsonrpc":"2.0","id":id,"error":{"code":-32602,"message":message}})
                )?;
                output.flush()?;
                continue;
            }
        }
        let result = match method {
            "initialize" => {
                initialized = true;
                Ok(
                    json!({"protocolVersion":PROTOCOL,"capabilities":{"tools":{}},"serverInfo":{"name":"tdark-engine","version":env!("CARGO_PKG_VERSION")},"instructions":"Consulte engine_status antes de editar. Listas são paginadas; não há captura automática nem execução arbitrária de código."}),
                )
            }
            "ping" => Ok(json!({})),
            _ if !initialized => Err((-32002, "Inicialize a sessão MCP".to_string())),
            "tools/list" => Ok(json!({"tools":tools(endpoint.writable)})),
            "tools/call" => {
                let name = request["params"]["name"].as_str().unwrap_or("");
                let arguments = request["params"]
                    .get("arguments")
                    .cloned()
                    .unwrap_or_else(|| json!({}));
                let response = call(endpoint, name, arguments)
                    .unwrap_or_else(|error| json!({"ok":false,"error":error.to_string()}));
                let is_error = response["ok"] != true;
                let value = if is_error {
                    json!({"error":response["error"]})
                } else {
                    response["value"].clone()
                };
                Ok(
                    json!({"content":[{"type":"text","text":serde_json::to_string(&value)?}],"structuredContent":value,"isError":is_error}),
                )
            }
            _ => Err((-32601, "Método desconhecido".to_string())),
        };
        let response = match result {
            Ok(result) => json!({"jsonrpc":"2.0","id":id,"result":result}),
            Err((code, message)) => {
                json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":message}})
            }
        };
        writeln!(output, "{response}")?;
        output.flush()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stdio_protocol_roundtrip_queries_the_real_bridge_and_cleans_up() {
        let directory = std::env::temp_dir().join(format!(
            "tdark-mcp-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let bridge = Bridge::listen(&directory, false).unwrap();
        let path = bridge.path.clone();
        let endpoint = bridge.endpoint.clone();
        let client = thread::spawn(move || {
            let input = b"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\",\"params\":{\"protocolVersion\":\"2025-11-25\"}}\n{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}\n{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"tools/list\"}\n{\"jsonrpc\":\"2.0\",\"id\":3,\"method\":\"tools/call\",\"params\":{\"name\":\"engine_status\"}}\n";
            let mut output = vec![];
            serve(&endpoint, &input[..], &mut output).unwrap();
            let values = String::from_utf8(output)
                .unwrap()
                .lines()
                .map(|line| serde_json::from_str::<Value>(line).unwrap())
                .collect::<Vec<_>>();
            assert_eq!(values.len(), 3);
            assert_eq!(values[0]["result"]["protocolVersion"], PROTOCOL);
            assert_eq!(values[1]["result"]["tools"].as_array().unwrap().len(), 4);
            assert_eq!(values[2]["result"]["structuredContent"]["tick"], 42);
            assert_eq!(values[2]["result"]["isError"], false);
            let mut wrong = endpoint.clone();
            wrong.token = "invalid".into();
            assert_eq!(
                call(&wrong, "engine_status", json!({})).unwrap()["ok"],
                false
            );
            assert_eq!(
                call(
                    &endpoint,
                    "scene_transform",
                    json!({"id":1,"position":[0,1,2]})
                )
                .unwrap()["ok"],
                false
            );
        });
        let deadline = Instant::now() + Duration::from_secs(3);
        while Instant::now() < deadline {
            if let Some(request) = bridge.next() {
                assert_eq!(request.tool, "engine_status");
                request.respond(Ok(json!({"tick":42})));
                break;
            }
            thread::sleep(Duration::from_millis(5));
        }
        client.join().unwrap();
        drop(bridge);
        assert!(!path.exists());
        for path in [
            directory.join(".tdark/mcp"),
            directory.join(".tdark"),
            directory,
        ] {
            fs::remove_dir(path).unwrap();
        }
    }
    #[test]
    fn schemas_and_message_bounds_are_enforced() {
        for args in [
            json!({"limit":101}),
            json!({"limit":0}),
            json!({"limit":-1}),
            json!({"limit":"10"}),
            json!({"unknown":true}),
        ] {
            assert!(validate_arguments("scene_entities", &args, false).is_err());
        }
        assert!(validate_arguments("scene_entity", &json!({}), false).is_err());
        assert!(
            validate_arguments("scene_transform", &json!({"id":1,"scale":[1,1]}), true).is_err()
        );
        assert!(
            validate_arguments("scene_entities", &json!({"limit":10,"offset":0}), false).is_ok()
        );
        let bytes = vec![b'x'; MAX_MESSAGE as usize + 1];
        assert!(read_message(&mut &bytes[..]).is_err());
    }
}

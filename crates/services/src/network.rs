//! Native optional network services. QUIC clients submit actions, never transforms.
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    net::SocketAddr,
    sync::Arc,
    time::{Duration, Instant},
};
use tdark_core::{
    physics::{FIXED_DT, Physics},
    scene::{EntityId, Scene, SceneEntity},
    simulation::InputFrame,
};
use tokio::sync::Mutex;
use tokio_util::sync::CancellationToken;

#[derive(Debug, thiserror::Error)]
pub enum NetworkError {
    #[error("Operação cancelada")]
    Cancelled,
    #[error("Tempo de rede esgotado")]
    Timeout,
    #[error("Rede: {0}")]
    Transport(String),
    #[error("Protocolo: {0}")]
    Protocol(String),
}
type Cache = HashMap<String, (Instant, Arc<Vec<u8>>)>;
pub struct HttpClient {
    client: reqwest::Client,
    cache: Mutex<Cache>,
    pub ttl: Duration,
    pub max_bytes: usize,
}
impl Default for HttpClient {
    fn default() -> Self {
        Self {
            client: reqwest::Client::builder()
                .timeout(Duration::from_secs(15))
                .build()
                .expect("rustls client"),
            cache: Mutex::new(HashMap::new()),
            ttl: Duration::from_secs(60),
            max_bytes: 8 * 1024 * 1024,
        }
    }
}
impl HttpClient {
    pub async fn get(
        &self,
        url: &str,
        cancel: &CancellationToken,
    ) -> Result<Arc<Vec<u8>>, NetworkError> {
        if cancel.is_cancelled() {
            return Err(NetworkError::Cancelled);
        }
        if let Some((at, data)) = self.cache.lock().await.get(url)
            && at.elapsed() < self.ttl
        {
            return Ok(data.clone());
        }
        let work = async {
            let mut response = self
                .client
                .get(url)
                .send()
                .await
                .map_err(|e| NetworkError::Transport(e.to_string()))?
                .error_for_status()
                .map_err(|e| NetworkError::Transport(e.to_string()))?;
            let mut data = vec![];
            while let Some(chunk) = response
                .chunk()
                .await
                .map_err(|e| NetworkError::Transport(e.to_string()))?
            {
                if data.len() + chunk.len() > self.max_bytes {
                    return Err(NetworkError::Protocol(
                        "Resposta HTTP excede o orçamento".into(),
                    ));
                }
                data.extend_from_slice(&chunk);
            }
            let data = Arc::new(data);
            self.cache
                .lock()
                .await
                .insert(url.into(), (Instant::now(), data.clone()));
            Ok(data)
        };
        tokio::select! {biased;_=cancel.cancelled()=>Err(NetworkError::Cancelled),result=work=>result}
    }
    pub async fn invalidate(&self, url: &str) {
        self.cache.lock().await.remove(url);
    }
}
pub async fn websocket_echo(
    url: &str,
    message: &str,
    cancel: &CancellationToken,
) -> Result<String, NetworkError> {
    use futures_util::{SinkExt, StreamExt};
    let operation = async {
        let (mut ws, _) = tokio_tungstenite::connect_async(url)
            .await
            .map_err(|e| NetworkError::Transport(e.to_string()))?;
        ws.send(tokio_tungstenite::tungstenite::Message::Text(
            message.into(),
        ))
        .await
        .map_err(|e| NetworkError::Transport(e.to_string()))?;
        let response = ws
            .next()
            .await
            .ok_or_else(|| NetworkError::Protocol("WebSocket fechado".into()))?
            .map_err(|e| NetworkError::Transport(e.to_string()))?;
        response
            .into_text()
            .map(|s| s.to_string())
            .map_err(|e| NetworkError::Protocol(e.to_string()))
    };
    tokio::select! {_=cancel.cancelled()=>Err(NetworkError::Cancelled),result=tokio::time::timeout(Duration::from_secs(15),operation)=>result.map_err(|_|NetworkError::Timeout)?}
}
#[derive(Clone, Serialize, Deserialize)]
pub struct ClientAction {
    pub sequence: u64,
    pub movement: [f32; 3],
    pub jump: bool,
}
#[derive(Clone, Serialize, Deserialize)]
pub struct ServerState {
    pub tick: u64,
    pub controlled_entity: EntityId,
    pub scene: Scene,
}
struct Peer {
    entity: EntityId,
    last_sequence: u64,
    input: InputFrame,
    last_input: Instant,
}
struct Authority {
    scene: Scene,
    physics: Physics,
    peers: HashMap<u64, Peer>,
    tick: u64,
    next_peer: u64,
}
impl Authority {
    fn new(scene: Scene) -> Self {
        let physics = Physics::new(&scene);
        Self {
            scene,
            physics,
            peers: HashMap::new(),
            tick: 0,
            next_peer: 0,
        }
    }
    fn join(&mut self) -> u64 {
        self.next_peer += 1;
        let key = self.next_peer;
        let mut e = SceneEntity::living();
        e.name = format!("Player {key}");
        e.transform.position.x = key as f32 * 2.;
        let id = e.id;
        self.scene.entities.push(e);
        self.physics = Physics::new(&self.scene);
        self.peers.insert(
            key,
            Peer {
                entity: id,
                last_sequence: 0,
                input: InputFrame::default(),
                last_input: Instant::now(),
            },
        );
        key
    }
    fn step(&mut self) {
        for p in self.peers.values_mut() {
            if p.last_input.elapsed() > Duration::from_millis(250) {
                p.input.direction = glam::Vec3::ZERO;
                p.input.jump = false;
            }
            self.physics
                .move_character(p.entity, p.input.direction, 4.5, p.input.jump);
            p.input.jump = false;
        }
        self.physics.step();
        self.physics.sync(&mut self.scene);
        self.scene.environment.tick(FIXED_DT, false);
        self.tick += 1;
    }
}
/// Certificate pinning is explicit: the caller distributes/trusts this DER certificate.
pub fn localhost_server() -> Result<(quinn::Endpoint, Vec<u8>), NetworkError> {
    let certified = rcgen::generate_simple_self_signed(vec!["localhost".into()])
        .map_err(|e| NetworkError::Transport(e.to_string()))?;
    let cert = certified.cert.der().clone();
    let der = cert.to_vec();
    let key = rustls::pki_types::PrivatePkcs8KeyDer::from(certified.signing_key.serialize_der());
    let mut config = quinn::ServerConfig::with_single_cert(vec![cert], key.into())
        .map_err(|e| NetworkError::Transport(e.to_string()))?;
    let transport = Arc::get_mut(&mut config.transport).expect("unique transport");
    transport.max_concurrent_bidi_streams(8_u32.into());
    transport.max_idle_timeout(Some(Duration::from_secs(10).try_into().unwrap()));
    quinn::Endpoint::server(config, "127.0.0.1:0".parse().unwrap())
        .map(|e| (e, der))
        .map_err(|e| NetworkError::Transport(e.to_string()))
}
pub fn trusted_client(cert: Vec<u8>) -> Result<quinn::Endpoint, NetworkError> {
    let mut roots = rustls::RootCertStore::empty();
    roots
        .add(rustls::pki_types::CertificateDer::from(cert))
        .map_err(|e| NetworkError::Transport(e.to_string()))?;
    let config = quinn::ClientConfig::with_root_certificates(Arc::new(roots))
        .map_err(|e| NetworkError::Transport(e.to_string()))?;
    let mut endpoint = quinn::Endpoint::client("127.0.0.1:0".parse().unwrap())
        .map_err(|e| NetworkError::Transport(e.to_string()))?;
    endpoint.set_default_client_config(config);
    Ok(endpoint)
}
pub async fn serve(
    endpoint: quinn::Endpoint,
    scene: Scene,
    cancel: CancellationToken,
) -> Result<(), NetworkError> {
    let world = Arc::new(Mutex::new(Authority::new(scene)));
    let ticker_world = world.clone();
    let ticker_cancel = cancel.clone();
    let ticker = tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs_f32(FIXED_DT));
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            tokio::select! {_=ticker_cancel.cancelled()=>break,_=interval.tick()=>ticker_world.lock().await.step()}
        }
    });
    let mut peers = tokio::task::JoinSet::new();
    loop {
        tokio::select! {
            _ = cancel.cancelled() => break,
            Some(result) = peers.join_next(), if !peers.is_empty() => {
                match result {
                    Ok(Ok(())) => {},
                    Ok(Err(error)) => eprintln!("QUIC peer: {error}"),
                    Err(error) => eprintln!("QUIC task: {error}"),
                }
            }
            incoming = endpoint.accept() => {
                let Some(incoming) = incoming else { break; };
                if peers.len() >= 16 { incoming.refuse(); continue; }
                peers.spawn(serve_peer(incoming, world.clone(), cancel.clone()));
            }
        }
    }
    endpoint.close(0_u32.into(), b"shutdown");
    ticker.abort();
    peers.abort_all();
    let _ = ticker.await;
    Ok(())
}
async fn serve_peer(
    incoming: quinn::Incoming,
    world: Arc<Mutex<Authority>>,
    cancel: CancellationToken,
) -> Result<(), NetworkError> {
    let connection = incoming
        .await
        .map_err(|e| NetworkError::Transport(e.to_string()))?;
    let key = world.lock().await.join();
    let result = async {
        loop {
            let stream = tokio::select! {
                _=cancel.cancelled()=>break,
                result=connection.accept_bi()=>match result{Ok(s)=>s,Err(_)=>break},
            };
            let (mut send, mut recv) = stream;
            let bytes = tokio::time::timeout(Duration::from_secs(5), recv.read_to_end(4096))
                .await
                .map_err(|_| NetworkError::Timeout)?
                .map_err(|e| NetworkError::Transport(e.to_string()))?;
            let action: ClientAction = serde_json::from_slice(&bytes)
                .map_err(|e| NetworkError::Protocol(e.to_string()))?;
            let response = {
                let mut w = world.lock().await;
                let peer = w
                    .peers
                    .get_mut(&key)
                    .ok_or_else(|| NetworkError::Protocol("Peer ausente".into()))?;
                let movement = glam::Vec3::from(action.movement);
                if !movement.is_finite() || action.sequence <= peer.last_sequence {
                    return Err(NetworkError::Protocol("Acao invalida ou repetida".into()));
                }
                peer.last_sequence = action.sequence;
                peer.last_input = Instant::now();
                peer.input.direction = movement.with_y(0.).clamp_length_max(1.);
                peer.input.jump = action.jump;
                let entity = peer.entity;
                ServerState {
                    tick: w.tick,
                    controlled_entity: entity,
                    scene: w.scene.clone(),
                }
            };
            send.write_all(
                &serde_json::to_vec(&response)
                    .map_err(|e| NetworkError::Protocol(e.to_string()))?,
            )
            .await
            .map_err(|e| NetworkError::Transport(e.to_string()))?;
            send.finish()
                .map_err(|e| NetworkError::Transport(e.to_string()))?;
        }
        Ok(())
    }
    .await;
    let mut world = world.lock().await;
    if let Some(peer) = world.peers.remove(&key) {
        world.scene.entities.retain(|e| e.id != peer.entity);
        world.physics = Physics::new(&world.scene);
    }
    result
}

pub async fn connect(
    endpoint: &quinn::Endpoint,
    address: SocketAddr,
) -> Result<quinn::Connection, NetworkError> {
    endpoint
        .connect(address, "localhost")
        .map_err(|e| NetworkError::Transport(e.to_string()))?
        .await
        .map_err(|e| NetworkError::Transport(e.to_string()))
}
pub async fn action(
    connection: &quinn::Connection,
    input: ClientAction,
) -> Result<ServerState, NetworkError> {
    let operation = async {
        let (mut send, mut recv) = connection
            .open_bi()
            .await
            .map_err(|e| NetworkError::Transport(e.to_string()))?;
        send.write_all(
            &serde_json::to_vec(&input).map_err(|e| NetworkError::Protocol(e.to_string()))?,
        )
        .await
        .map_err(|e| NetworkError::Transport(e.to_string()))?;
        send.finish()
            .map_err(|e| NetworkError::Transport(e.to_string()))?;
        let bytes = recv
            .read_to_end(2 * 1024 * 1024)
            .await
            .map_err(|e| NetworkError::Transport(e.to_string()))?;
        serde_json::from_slice(&bytes).map_err(|e| NetworkError::Protocol(e.to_string()))
    };
    tokio::time::timeout(Duration::from_secs(5), operation)
        .await
        .map_err(|_| NetworkError::Timeout)?
}
#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn two_real_quic_clients_and_authority() {
        let _ = rustls::crypto::ring::default_provider().install_default();
        let (server, cert) = localhost_server().unwrap();
        let addr = server.local_addr().unwrap();
        let cancel = CancellationToken::new();
        let task = tokio::spawn(serve(
            server,
            Scene::new(&Default::default()),
            cancel.clone(),
        ));
        let a = trusted_client(cert.clone()).unwrap();
        let b = trusted_client(cert).unwrap();
        let ca = connect(&a, addr).await.unwrap();
        let cb = connect(&b, addr).await.unwrap();
        let s1 = action(
            &ca,
            ClientAction {
                sequence: 1,
                movement: [999., 0., 0.],
                jump: false,
            },
        )
        .await
        .unwrap();
        let s2 = action(
            &cb,
            ClientAction {
                sequence: 1,
                movement: [-1., 0., 0.],
                jump: false,
            },
        )
        .await
        .unwrap();
        assert_ne!(s1.controlled_entity, s2.controlled_entity);
        tokio::time::sleep(Duration::from_millis(250)).await;
        let next = action(
            &ca,
            ClientAction {
                sequence: 2,
                movement: [0.; 3],
                jump: false,
            },
        )
        .await
        .unwrap();
        assert!(next.tick > s1.tick);
        let distance = next
            .scene
            .entity(s1.controlled_entity)
            .unwrap()
            .transform
            .position
            .x
            - s1.scene
                .entity(s1.controlled_entity)
                .unwrap()
                .transform
                .position
                .x;
        assert!(distance > 0.1 && distance < 3.);
        cancel.cancel();
        task.await.unwrap().unwrap();
    }
    #[tokio::test]
    async fn http_cache_cancellation_and_io_failure() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let task = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut bytes = [0; 1024];
            let _ = socket.read(&mut bytes).await;
            socket
                .write_all(
                    b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\nConnection: close\r\n\r\nhello",
                )
                .await
                .unwrap();
        });
        let client = HttpClient::default();
        let cancel = CancellationToken::new();
        let url = format!("http://{addr}/");
        let a = client.get(&url, &cancel).await.unwrap();
        task.await.unwrap();
        let b = client.get(&url, &cancel).await.unwrap();
        assert!(Arc::ptr_eq(&a, &b));
        cancel.cancel();
        assert!(matches!(
            client.get(&url, &cancel).await,
            Err(NetworkError::Cancelled)
        ));
        client.invalidate(&url).await;
        assert!(client.get(&url, &CancellationToken::new()).await.is_err());
    }
    #[tokio::test]
    async fn websocket_real_echo() {
        use futures_util::{SinkExt, StreamExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let (stream, _) = listener.accept().await.unwrap();
            let mut ws = tokio_tungstenite::accept_async(stream).await.unwrap();
            let msg = ws.next().await.unwrap().unwrap();
            ws.send(msg).await.unwrap();
        });
        let result = websocket_echo(&format!("ws://{addr}/"), "tdark", &CancellationToken::new())
            .await
            .unwrap();
        assert_eq!(result, "tdark");
        server.await.unwrap();
    }
}

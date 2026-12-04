# Auditoria do escopo original

O aceite integral permanece **aberto**. Esta lista acompanha todos os grupos do plano; um teste de núcleo não comprova interação, áudio percebido, outro sistema operacional ou suporte de GPU. A especificação é [PLAN.md](PLAN.md), preservada byte a byte do anexo. [STATUS.md](STATUS.md) descreve a implementação atual.

O pedido posterior substituiu o Play em processo filho por execução dentro do
editor. Esse fluxo já usa um módulo de scripts independente, sem Cargo no botão
Jogar. O FPS, o arraste GLTF e os reflexos fora da câmera têm evidência Windows
nas séries recentes; as linhas históricas abaixo não devem ser tomadas como
estado final desses recursos. A série `captures/reflections-v2` registra a
correção da acumulação e o controle negativo. Os antigos testes Rust não foram
repetidos após a atualização para Bevy 0.20; só devem ser executados por pedido
explícito do usuário.

| ID | Requisito e evidência necessária | Estado atual |
| --- | --- | --- |
| U1 | Git inicializado, ignore apropriado, trabalho preservado, sem PR automático | Entregue localmente em `main`; nenhum remoto, commit ou PR criado |
| U2 | AGENTS, CLAUDE, Cursor e ignore sincronizados por qualquer origem | Watcher ativo, revisão comum, hook/CI e três testes de alterações, conflitos e concorrência |
| U3 | Fotos reais durante a implementação, preservando o progresso | Capturas GPU em `captures/`, pastas por iteração e relatórios; revisão interativa do desktop pendente |
| E1 | Editores Windows/Linux/macOS ARM, MIT/Apache, importadores, bibliotecas, alvos/builds, runtime com módulos e código Rust do jogo | Workspace, licença, binários Windows e empacotamento existem; compilação do código de cada jogo, módulos selecionáveis efetivos e outros sistemas pendentes |
| E2 | Nova cena: terreno 1 m editável/colisão, céu/sol/spawn, prefab configurado ou Living completo e aviso de referência inválida | Implementado e testes de prefab válido/ausente/inexistente passam; validação semântica de prefabs malformados e aceite interativo nos três SOs pendentes |
| E3 | Primeira/terceira/alternável, terceira padrão, perspectiva inicial e ação configuráveis, câmera evita obstáculos e listener acompanha | Implementado; varredura e consultas testadas; percurso interativo das perspectivas e oclusões pendente |
| E4 | Seletor de projetos, abas/docking, hierarquia, inspetor, câmera de edição, gizmos, escultura, menus em português e título de capacidades | Editor nativo renderizado e capturado; revisão de todos os gestos e fluxos de projeto pendente |
| E5 | Play filho no viewport, pausa/stop, aplicar seleção/cena por ID, escrita atômica/undo e descarte | Processo real testado, incluindo alterações recusadas, reconciliação sem rebobinar outros objetos e recuperação; manipulação interativa pendente |
| P1 | Seis primitivas próprias indexadas, normais/UV/tangentes, tesselação, sharing, batching e colisores analíticos; persistência/exportação | Geometria/cache/colisão testados e imagens reais; matriz interativa de variantes, sharing no renderer e exportação de cada variante pendentes |
| P2 | Dia/noite HH:MM, slider, automático, duração, padrão fixo 12:00, sol/céu/ambiente, API e pausa consistentes | Relógio e meia-noite testados, amanhecer/meio-dia/noite capturados; comparação controlada entre editor e jogo em cada SO pendente |
| P3 | Todos os componentes de cena, render, áudio, física e gameplay, incluindo sensores e registro nos sistemas | Tipos serializados e sistemas básicos existem; APIs de extensão de componentes/projetos e validação de todas as combinações pendentes |
| P4 | Inspetor gerado de tipos Rust, campos numéricos/texto/bool, ativação, referências tipadas por arraste e composição Living/Monster | Derive, inspetor genérico, referências Living e Animator implementados; extensão por código de jogo e revisão de todos os tipos pendentes |
| P5 | glam 2D/3D/4D/quat/matrizes e operações, Y/XZ/metros, local/mundial, altura/dimensões, proporção/grade/assentar | APIs e controles implementados, hierarquia/YXZ e dimensões testados; matriz interativa de pais/escalas e assentamento pendente |
| F1 | Rapier 60 Hz/interpolação, materiais/CCD, bake incremental, controlador rampas/degraus, empurrão/juntas/forças/contatos | Testes de simulação, compartilhamento de blocos, preservação de corpos/juntas e ragdoll passam; curso físico completo e revisão visual pendentes |
| F2 | Raycast primeiro/todos, overlap, esfera/cápsula sweep, projeção; filtros e resultados completos em metros usados pelos sistemas | Consultas e filtros testados. Overlap oferece IDs; falta oferecer também detalhes por colisor/ponto/normal/distância, como nas outras consultas |
| F3 | Passos por distância/marcadores e superfície, navmesh/repath/avoidance, sugestão de ragdoll, caixa/porta/aliado/inimigo | Implementado e testado; relatórios reais de passos e captura de navmesh. Revisão auditiva, ajuste de marcadores e estabilidade de humanoides reais pendentes |
| D1 | Botão/atalho ocultável, mesma telemetria, FPS renderizado/apresentado, 1% low, CPU/GPU, RAM/VRAM, disco/rede/latência e DLSS/FG | Loop/P99/RAM e simulação disponíveis. Apresentação, GPU/VRAM, disco/rede e caminhos DLSS/FG ainda pendentes; UI indica indisponibilidade |
| D2 | Configurações Rust e cinco volumes, prévia/confirmar/rollback em até 15 s, falhas e Alt+Enter pela mesma API | API e buses ao vivo implementados; relógio real usado no prazo. Expiração testada; falhas reais de dispositivo e troca de modo interativa pendentes |
| D3 | Vulkan/Metal, PBR/HDR, caches persistentes, mipmaps/compressão por alvo, RT sombras/reflexos, DLSS SR, FG 2× Windows/Linux e UI separada | Vulkan/PBR/HDR/sombras raster e UI separada funcionam no Windows. Demais caminhos e validação de hardware pendentes |
| D4 | Áudio espacial, DPI, fontes variáveis/cache de glifos/texto 3D extrudado, glTF skins/clipes e catálogo aberto sem conta/chave/pagamento | Áudio, DPI/egui, importador e catálogo existem; amostra CC0 com licença incluída. Fontes variáveis, extrusão 3D e validação representativa de rigs pendentes |
| D5 | Release/LTO/símbolos, conteúdo base/cena, loader RAM/VRAM sob demanda, quatro formatos, HTTP cache/cancel, WS/QUIC autoritativo, erros e Wasm | Release Windows, formatos, HTTP/WS/QUIC loopback e Wasm testados. Loader gráfico com budgets, sessão multiplayer/UI e distribuição dos outros SOs pendentes. WebGL 2 permanece marco posterior conforme plano |
| A1 | Nos três SOs: cenas nas três condições de prefab, movimento/câmera/áudio/medidas/grade/drag/raycast/salvar Play | Contratos automatizados e execução Windows parciais; aceite interativo e outros SOs não comprovados |
| A2 | Múltiplas instâncias das seis primitivas, sharing, colisores/dimensões, salvar/exportar e nenhuma mesh externa | Testes e cena demonstram a base; matriz completa de instâncias/exportações nos três SOs pendente |
| A3 | Amanhecer/meio-dia/noite, sombras, meia-noite, pausa e hora inicial editor/executável | Testes e capturas Windows parciais; matriz de consistência nos três SOs pendente |
| A4 | Overlay/atalho, confirmação/expiração de vídeo, ragdoll/física/repath, multiplayer dois clientes e falhas I/O/rede | Contratos de processo, I/O concorrente e dois clientes QUIC reais passam; integração da sessão ao jogo e aceite através da UI pendentes |
| A5 | Tamanho, inicialização, RAM/VRAM, P99, custo overlay, descarregar cenas e RT/DLSS/FG em hardware compatível | Tamanho de pacotes e amostras de RAM/quadro registrados. Benchmark controlado, descarregamento gráfico e caminhos de hardware pendentes |

## Evidências reproduzíveis

- `cargo test --workspace --locked`: contratos de núcleo, importação, processo filho e serviços. Não abre uma sessão interativa de usuário.
- `cargo clippy --workspace --all-targets --locked -- -D warnings` e `cargo fmt --all -- --check`.
- `cargo check -p tdark-core --target wasm32-unknown-unknown --locked`: somente o núcleo, conforme o marco do plano.
- `python scripts/test_sync.py` e `python scripts/sync_instructions.py --check`.
- `python examples/tdark-sandbox/scripts/validate_footsteps.py`: processo Release e arquivos WAV selecionados pelos três pisos; exige um Release atualizado.
- `python examples/tdark-sandbox/scripts/validate_footsteps.py --scene examples/tdark-sandbox/Assets/Scenes/humanoid.json --report docs/captures/humanoid-audio-events.json`: eventos por marcadores do rig filho, verificando erro de fase dentro de um passo físico.
- `tdark-editor --capture-tour --capture-dir docs/captures/nova-iteracao`: capturas do próprio renderer e relatório de PIDs/métricas; a inspeção das imagens continua necessária.

`validation.json` registra a última rodada fechada. Builds ou capturas em andamento não a substituem até serem conferidos. Um workflow configurado não comprova que o CI foi executado.

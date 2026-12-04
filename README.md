# TDark Engine

Editor 3D nativo em Rust com cenas prontas para jogar, física Rapier e runtime em processo separado. Licenciado sob **MIT OU Apache-2.0**.

A amostra de personagem Kenney tem licença **CC0**, preservada junto do asset.

Esta é a implementação inicial executável. A cobertura exata e os itens restantes do plano estão em [docs/STATUS.md](docs/STATUS.md). O [plano original](docs/PLAN.md) foi preservado.

Guia em português: [GUIA](docs/GUIA.md). Pedido consolidado: [PEDIDO](docs/PEDIDO.md).
API dos componentes: [API-DO-JOGO](docs/API-DO-JOGO.md).
Objetos reutilizáveis e personagem armado: [Prefabs e personagens](docs/PREFABS-E-PERSONAGENS.md).

## Executar

Requer Rust estável com toolchain nativa e GPU com Vulkan (Windows/Linux) ou Metal (macOS Apple Silicon). Windows requer as ferramentas C++ do Visual Studio. Linux requer `libasound2-dev libudev-dev libwayland-dev libxkbcommon-dev pkg-config`.

```sh
cargo build --workspace --bins --locked
target/debug/tdark-editor
python scripts/dev.py
```

Para DirectX 12 no Windows, prepare o compilador de shaders junto do executável:
`python scripts/setup_dxc.py --destination target/debug` (use `target/release`
para Release). O script verifica o SHA256 do pacote Microsoft e preserva as
licenças. A integração atual detecta DLSS/FSR em DX12, mas Solari RT/Path Tracing
ainda exige uma capacidade de arrays de buffers disponível apenas no caminho
Vulkan usado aqui. Detalhes e evidências estão em [STATUS](docs/STATUS.md).

Sem argumentos, o editor abre a tela de criação e projetos recentes. O exemplo é um projeto Cargo independente em `examples/tdark-sandbox`; contém o código de Monster, Ally e Door, cenas e assets. Para abri-lo:

```sh
target/debug/tdark-editor --project caminho/do/projeto --scene caminho/da/cena.json
target/debug/tdark-editor --project examples/tdark-sandbox
```

No Windows, os binários têm extensão `.exe`. `F5` inicia/para o Play, `F6` pausa e `F9` grava uma captura do viewport. WASD move, Espaço pula, E interage. A câmera começa em terceira pessoa; o modo alternável e a perspectiva inicial são configurados no projeto. A câmera evita obstáculos com varredura de esfera. O mapa de ações descreve os atalhos suportados; o remapeamento completo ainda está em desenvolvimento.

Na edição, botão direito + arrastar orbita, roda aproxima e F foca a seleção. Clique no viewport ou na hierarquia para selecionar. Arraste as abas para encaixar, redimensionar ou destacar painéis. O inspetor mostra medidas em metros, encaixe na grade e assentamento no terreno. O pincel de Terrain eleva o ponto clicado; Shift rebaixa.

O Play carrega o m?dulo de scripts no pr?prio editor. Jogar n?o chama Cargo; o watcher atualiza o m?dulo em segundo plano quando o c?digo muda. **Aplicar cena** e **Aplicar seleção** gravam propriedades por ID persistente atomicamente e registram uma operação de desfazer. Parar descarta o estado temporário restante. Os arquivos de sessão ficam em `.tdark/`, ignorados pelo Git.

Terrain oferece visualização da navmesh e das rotas. Escultura reconstrói somente os blocos afetados de renderização, colisão e navegação. A física mantém 60 Hz e o viewport interpola os estados recebidos. No inspetor, FootstepEmitter configura amostras por superfície e passada em metros; Animator configura marcadores de contato em segundos do clip. Os pisos de madeira e metal da demonstração usam sons distintos. Os volumes Geral, Passos, Objetos, Música e Interface afetam fontes em reprodução.

`examples/tdark-sandbox/Assets/Scenes/humanoid.json` usa uma amostra CC0 Kenney com esqueleto, skin e Walk. O Living físico referencia o Animator do rig filho; a malha mantém suas proporções em metros. Os marcadores sugeridos podem ser ajustados ao contato no inspetor. Origem e licença estão em `examples/tdark-sandbox/Assets/kenney`.

Alt+Shift+F3 alterna o overlay no jogo; ele começa oculto. Alt+Enter usa a API de prévia para alternar janela/sem bordas. Alterações de vídeo precisam de confirmação em até 15 segundos. Valores de GPU, VRAM, apresentação, DLSS, RT e Frame Generation não são inventados quando não há integração.

O editor observa apenas o código Rust e o manifesto do projeto. Compila em segundo plano ao detectar alterações e inicia o Play solicitado após o build. Cenas e assets não disparam compilação Rust. As abas Scene e Game alternam entre a câmera de desenvolvimento e a câmera do jogador.

## Validar e distribuir

Os comandos de teste abaixo são para execução sob pedido explícito. Não os repita a cada alteração. O CI executa suas verificações na publicação de alterações.

```sh
cargo fmt --all -- --check
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
rustup target add wasm32-unknown-unknown
cargo check -p tdark-core --target wasm32-unknown-unknown --locked
python scripts/test_sync.py
python scripts/sync_instructions.py --check
cargo build -p tdark-desktop --bins --release --locked
python scripts/package.py --profile release
```

O workflow faz a mesma validação e prepara pacotes separados para Windows, Linux e macOS ARM. Configurar CI não equivale a executar ou testar esses outros sistemas localmente. `Arquivo → Exportar jogo` copia o runtime do perfil atual e produz os manifests de conteúdo base e da cena em `dist/`.

## Código e evidência

| Diretório | Responsabilidade |
| --- | --- |
| `crates/core` | Tipos de cena, meshes, física, navegação, relógio, configurações, assets e serialização |
| `crates/derive` | `#[derive(SceneType)]`, composição e metadados de campos |
| `crates/desktop` | Editor, viewport, importador glTF e executável do jogo |
| `crates/services` | HTTP cancelável com cache, WebSocket e servidor autoritativo QUIC |
| `examples/tdark-sandbox` | Projeto, cena e variantes de passos sintetizadas localmente |
| `docs/captures` | Capturas reais e relatório da execução |

O núcleo usa Y para cima, plano XZ e 1 unidade = 1 metro. As primitivas não dependem de malhas externas. O teste QUIC abre dois clientes reais em loopback, confia explicitamente no certificado do servidor e limita movimento no servidor. Essa camada ainda precisa ser ligada ao fluxo de multiplayer no editor.

## Instruções sincronizadas

AGENTS.md, CLAUDE.md e `.cursor/rules/project.mdc` compartilham o mesmo corpo. Alterar qualquer um propaga a regra aos outros durante `python scripts/dev.py` ou `python scripts/sync_instructions.py --watch`. Alterações em `.gitignore` e arquivos adicionais de `.cursor/` atualizam a revisão nos pares. O sincronizador recusa duas edições conflitantes; use `--source AGENTS.md` (ou outro arquivo gerenciado) para resolver conscientemente.

O hook está habilitado por `git config core.hooksPath .githooks`, e o CI rejeita divergências. Sem watcher ativo, execute o sincronizador antes de commitar; hooks não observam edições em tempo real. Nenhum arquivo é adicionado ao índice automaticamente.

# TDark Engine — instruções compartilhadas

## Build and validation policy

- Use targeted `cargo check -p <package>` during development.
- Group related changes before running compilation checks.
- Do not execute full workspace builds after every individual modification.
- Prefer targeted tests over the entire test suite.
- Preserve incremental compilation caches.
- Never execute `cargo clean` without explicit approval.
- Run full release builds only during final validation or when specifically required.
- Do not repeatedly inspect unchanged files or regenerate existing assets.
- Do not replace `Option<T>` solely for presumed performance improvements.
- Profile actual bottlenecks before performing performance-related refactoring.

## Trabalho e Git

- Crie PR somente por pedido explícito. Use branch dedicada e deixe-a ativa. Não faça merge nem volte à base automaticamente.
- Preserve alterações existentes; não invente remoto, credenciais ou validações.
- A comparação entre implementações usa as branches locais `development` e `codex`. Mantenha o trabalho desta versão em `codex`; não altere a versão Claude nem faça merge entre as versões sem pedido.
- Priorize qualidade visual e modelos de qualidade. Não adote low poly ou minificação como objetivo de produto.
- Mantenha indentação e organização legíveis. Use rustfmt no Rust e blocos claros nos scripts; evite comprimir declarações, condicionais ou funções em linhas únicas.
- Engine nativa Rust, licença MIT OU Apache-2.0; Y para cima, XZ para o terreno, uma unidade equivale a um metro.
- `docs/PLAN.md` é a especificação do produto. `docs/STATUS.md` distingue entrega, limites e evidência. Não apresente recursos planejados como funcionais.

## Mapa e validação

- `crates/core`: cenas persistentes, geometria, física Rapier 60 Hz, relógio, navegação, configurações e contratos IPC; deve compilar para Wasm.
- `crates/derive`: metadados SceneType gerados de tipos Rust, com composição.
- `crates/desktop`: editor e runtime Bevy/egui; Play executa dentro do editor com um módulo de scripts já carregado. Não chame Cargo em Jogar. Compile scripts em segundo plano somente ao mudar código; assets e cenas não disparam builds. O executável independente é um alvo separado de distribuição.
- `crates/services`: HTTP cancelável, WebSocket e QUIC autoritativo.
- `cargo fmt --all -- --check`, `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings` e `python scripts/sync_instructions.py --check`.
- Execute testes Rust somente quando o usuário pedir explicitamente. Não rode cargo test, clippy ou cargo check após cada alteração. Agrupe mudanças antes de uma compilação necessária para executar o produto; não trate formatação como teste.
- Economize cota com buscas direcionadas: `rg -n 'termo' crates/desktop/src/arquivo.rs`, `rg --files crates/core/src`, `Get-Content -Encoding utf8 caminho -Tail 40` e `git diff --stat`. Leia somente os trechos necessários, limite saídas e reutilize evidências já obtidas. Evite reler arquivos inteiros, enumerar dependências ou repetir verificações sem mudança relevante.
- Procure primeiro com `rg` em diretórios específicos. Respeite `.rgignore` e `.cursorignore`; não enumere ou leia `target`, `dist`, builds, dependências, capturas, notices ou Cargo.lock por inteiro. Para lockfiles e relatórios grandes, busque apenas as entradas relevantes; para logs, leia no máximo as últimas 60 linhas inicialmente.
- Conteúdo, cenas e classes específicas de um jogo pertencem a um projeto independente. O exemplo fica em `examples/tdark-sandbox`, com manifesto Cargo próprio e fora dos membros do workspace. O core contém mecanismos reutilizáveis, sem definições específicas de perseguidores.
- Use `python scripts/dev.py` para sincronização automática das instruções durante desenvolvimento. Preserve Cargo.lock.
- Registre capturas reais em `docs/captures/` com descrição. Métricas indisponíveis devem aparecer como indisponíveis, nunca simuladas.
- Use `docs/PEDIDO.md` como pedido consolidado e `docs/GUIA.md` para a explicação em português. Preserve o plano original e documente limites em STATUS, sem repetir o histórico inteiro em cada turno.
- Não anuncie suporte a RT/DLSS/Frame Generation sem integração e teste reais. Alterações temporárias de Play só persistem por ação explícita do usuário, de forma atômica e desfazível.

## Sincronização obrigatória

- `.gitignore`, `AGENTS.md`, `CLAUDE.md` e todo o conteúdo de `.cursor/` formam um conjunto sincronizado.
- Ao editar AGENTS.md, CLAUDE.md ou `.cursor/rules/project.mdc`, execute `python scripts/sync_instructions.py`; o corpo das três regras deve permanecer idêntico.
- Regras adicionais `.cursor/rules/*.mdc` ou `.md` são incorporadas em um bloco gerado nos três arquivos de instruções; edite os arquivos de origem desse bloco. Alterações em `.gitignore` e outros arquivos de `.cursor/` atualizam a revisão em todos os pares; mantenha as regras de ignore no arquivo próprio.
- O watcher iniciado por `scripts/dev.py` propaga alterações. O hook de commit e o CI rejeitam divergências. Se dois corpos forem editados de formas diferentes, resolva o conflito com `--source` explícito; nunca sobrescreva silenciosamente.

<!-- instructions-revision: 22c95fc92a5c3eb7 -->

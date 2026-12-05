# 3. Arquitetura e contratos existentes

- Preserve Rust nativo, licença MIT OU Apache-2.0, eixo Y para cima, terreno no plano XZ e uma unidade igual a um metro.
- `crates/core`: cenas persistentes, geometria, física Rapier com timestep de 60 Hz, relógio, navegação, configurações e contratos IPC; preserve a compilação para Wasm.
- `crates/derive`: macros SceneType, composição e metadados tipados.
- `crates/desktop`: hosts do editor e runtime Bevy/egui. Separe internamente ferramentas editoriais, simulação, integração de renderização e serviços; não faça o runtime depender da interface editorial.
- `crates/services`: HTTP cancelável com cache, WebSocket e QUIC autoritativo.
- Projetos de jogo independentes possuem código, cenas, assets e manifestos próprios. `examples/tdark-sandbox` permanece fora dos membros do workspace; não introduza gameplay específico no core.
- Mantenha IDs persistentes, serialização versionada quando necessária, hierarquia consistente, ownership explícito e ciclo de vida de recursos verificável. Não serialize handles transitórios da GPU ou da física como identidades persistentes.
- Preserve Cargo.lock. Não modifique dependências vendorizadas sem necessidade concreta, justificativa e registro da alteração.
- Use Python apenas quando adequado à automação, preparação de SDKs, distribuição ou ferramentas offline. Não introduza Python como dependência do runtime ou caminho crítico por conveniência. Preserve os scripts de automação e sincronização existentes.

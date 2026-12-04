# TDark Sandbox

- Este é um projeto Cargo independente, mantido em `examples/tdark-sandbox`. As dependências da engine ficam em `../../crates`.
- Cenas, prefabs, classes e assets deste jogo ficam aqui. Não os coloque no core da engine.
- `src/gameplay` contém as definições Rust de Monster, Ally e Door; `src/game.rs` liga essas classes ao runtime.
- Preserve trabalho existente. Não crie PR ou faça merge sem pedido explícito.
- Execute testes somente quando o usuário pedir explicitamente. Prefira modelos de qualidade; primitivas são apenas o cenário de diagnóstico físico.
- Use rustfmt e indentação legível; não comprima funções ou condicionais em linhas únicas.
- Não leia target, dist, .tdark, assets binários ou lockfiles inteiros para obter contexto.

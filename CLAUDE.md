# TDark Engine — instruções essenciais

- Desenvolva uma engine 3D nativa, modular e leve. Priorize integridade dos dados, experiência, estabilidade/desempenho medidos, manutenção e novas funcionalidades, nessa ordem. Preserve qualidade visual e assets originais.
- Antes de editar, identifique subsistema, comportamento esperado, aceite e arquivos relevantes; apresente plano curto para mudanças arquiteturais ou multissistema. Preserve trabalho existente e compatibilidade; trabalhe em lotes delimitados, sem ampliar o escopo.
- Preserve Rust nativo, licença MIT OU Apache-2.0 e contratos compartilhados entre editor/runtime. Mudanças incompatíveis, de renderizador, linguagem ou dependências estruturais exigem aprovação explícita.
- Trabalhe na branch `codex`; não misture a implementação Claude. PR somente por pedido explícito, em branch dedicada mantida ativa; não faça merge nem retorne à base automaticamente.
- Não invente resultados, métricas ou suporte. Não entregue placeholders como recursos completos. Não reverta trabalho nem faça operações destrutivas sem autorização.
- Não faça novas capturas de tela sem novo pedido explícito. Testes, clippy, cargo check, builds e formatação exigem pedido explícito ou plano aprovado; agrupe-os ao final do lote. Preserve caches; nunca execute `cargo clean` sem autorização.
- Nunca teste, compile, instale targets ou valide WASM/WebAssembly, web, mobile ou outras plataformas adicionais sem pedido explícito do usuário para a plataforma. Um pedido genérico de implementação, correção, testes ou CI não autoriza ampliar os alvos.
- Economize leituras: use `rg` em caminhos específicos, respeite os ignores e leia apenas arquivos necessários. Não percorra código, documentação, assets, logs ou SPECS inteiras por rotina. Não inicie watchers, crie subagentes ou automações sem necessidade concreta.
- Ao concluir, informe mudanças, validações reais, pendências e bloqueios; registre o estado de forma concisa em `docs/STATUS.md`. Pare ao cumprir o aceite.

## SPECS sob demanda

Consulte [SPECS.md](SPECS.md) e leia somente as especificações aplicáveis: elas são obrigatórias no seu escopo. `docs/PLAN.md` define o produto; `docs/PEDIDO.md` consolida o pedido; `docs/GUIA.md` explica o uso; `docs/STATUS.md` registra entregas e limites. Não reescreva o plano nem amplie requisitos sem autorização.

## Organização e sincronização

O detalhamento fica em `SPECS/`; regras `.cursor/rules/NNN-tema.mdc` apontam para cada SPEC. Novos temas usam o próximo número e entram ao final do índice; não renumere os existentes. `project.mdc` conserva o nome por compatibilidade com o sincronizador.

Mantenha o mesmo corpo nas três entradas com `python scripts/sync_instructions.py` após editar o conjunto sincronizado (`AGENTS.md`, `CLAUDE.md`, `.gitignore` e `.cursor/`). Edite as fontes dos blocos gerados; em conflito, escolha `--source` explicitamente. Não copie nem invente a revisão. Consulte a SPEC 013 ao alterar essa organização.

<!-- cursor-additional-rules:start -->
## Regras adicionais do Cursor

### .cursor/rules/001-missao.mdc

Ao trabalhar em missão e prioridades, leia e siga `SPECS/001-missao.md`.

### .cursor/rules/002-escopo-e-git.mdc

Ao trabalhar em escopo, autonomia e git, leia e siga `SPECS/002-escopo-e-git.md`.

### .cursor/rules/003-arquitetura.mdc

Ao trabalhar em arquitetura e contratos, leia e siga `SPECS/003-arquitetura.md`.

### .cursor/rules/004-editor.mdc

Ao trabalhar em editor e experiência de desenvolvimento, leia e siga `SPECS/004-editor.md`.

### .cursor/rules/005-objetos-e-prefabs.mdc

Ao trabalhar em objetos, componentes e prefabs, leia e siga `SPECS/005-objetos-e-prefabs.md`.

### .cursor/rules/006-play-e-runtime.mdc

Ao trabalhar em play mode e runtime, leia e siga `SPECS/006-play-e-runtime.md`.

### .cursor/rules/007-renderizacao.mdc

Ao trabalhar em renderização e qualidade gráfica, leia e siga `SPECS/007-renderizacao.md`.

### .cursor/rules/008-fisica-e-gameplay.mdc

Ao trabalhar em física, gameplay e interatividade, leia e siga `SPECS/008-fisica-e-gameplay.md`.

### .cursor/rules/009-terreno-vegetacao-e-vento.mdc

Ao trabalhar em terreno, vegetação e vento, leia e siga `SPECS/009-terreno-vegetacao-e-vento.md`.

### .cursor/rules/010-assets-e-desempenho.mdc

Ao trabalhar em assets, desempenho e distribuição, leia e siga `SPECS/010-assets-e-desempenho.md`.

### .cursor/rules/011-aceite-e-evidencias.mdc

Ao trabalhar em aceite e evidências, leia e siga `SPECS/011-aceite-e-evidencias.md`.

### .cursor/rules/012-economia-e-validacao.mdc

Ao trabalhar em economia de contexto e validação, leia e siga `SPECS/012-economia-e-validacao.md`.

### .cursor/rules/013-organizacao-e-sincronizacao.mdc

Ao trabalhar em organização e sincronização, leia e siga `SPECS/013-organizacao-e-sincronizacao.md`.

<!-- cursor-additional-rules:end -->

<!-- instructions-revision: 78067949158edd42 -->

# SPECS — índice de instruções

Leia apenas as especificações pertinentes à tarefa. Elas detalham as entradas curtas; não substituem nem ampliam `docs/PLAN.md`.

| Ordem | Tema | Consultar quando |
| --- | --- | --- |
| 001 | [Missão e prioridades](SPECS/001-missao.md) | Direção do produto e prioridades. |
| 002 | [Escopo, autonomia e Git](SPECS/002-escopo-e-git.md) | Planejamento, preservação do trabalho e Git. |
| 003 | [Arquitetura e contratos](SPECS/003-arquitetura.md) | Crates, persistência e dependências. |
| 004 | [Editor e experiência de desenvolvimento](SPECS/004-editor.md) | Interface, inspector, biblioteca e docking. |
| 005 | [Objetos, componentes e prefabs](SPECS/005-objetos-e-prefabs.md) | SceneType, registro de classes e prefabs. |
| 006 | [Play Mode e runtime](SPECS/006-play-e-runtime.md) | Scripts, Play/Pause/Stop e estado autoral. |
| 007 | [Renderização e qualidade gráfica](SPECS/007-renderizacao.md) | PBR, backends, reflexos, RT/PT e DLSS/FSR. |
| 008 | [Física, gameplay e interatividade](SPECS/008-fisica-e-gameplay.md) | Rapier, interação, personagens e destruição. |
| 009 | [Terreno, vegetação e vento](SPECS/009-terreno-vegetacao-e-vento.md) | Escultura, superfícies, plantio e vento. |
| 010 | [Assets, desempenho e distribuição](SPECS/010-assets-e-desempenho.md) | Importação, licenças, otimização e distribuição. |
| 011 | [Aceite e evidências](SPECS/011-aceite-e-evidencias.md) | Classificação de entregas e limites da validação. |
| 012 | [Economia de contexto e validação](SPECS/012-economia-e-validacao.md) | Leituras pontuais, autorização e limites de execução. |
| 013 | [Organização e sincronização](SPECS/013-organizacao-e-sincronizacao.md) | Manutenção das instruções, SPECS e regras numeradas. |

A numeração registra a ordem de criação. Os temas 001–013 foram extraídos, na mesma ordem, do AGENTS original. Novas features ou temas independentes recebem o maior número existente mais um e entram ao final deste índice e de `.cursor/rules/`; não renumere nem reutilize números. Atualizações de um tema existente ficam nos arquivos atuais.

Cada SPEC tem uma regra `NNN-tema.mdc` correspondente, com referência ao detalhe e aplicação por contexto. `project.mdc` é a única entrada sem número, preservada para compatibilidade com o sincronizador. Não copie as SPECS completas para as entradas ou regras.

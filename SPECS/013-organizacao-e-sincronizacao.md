# 13. Organização e sincronização

- `AGENTS.md`, `CLAUDE.md` e `.cursor/rules/project.mdc` são entradas curtas com o mesmo corpo, mantido pelo sincronizador existente. `project.mdc` conserva o nome por compatibilidade; os temas ficam nas regras numeradas.
- `SPECS.md` é o índice. O detalhamento obrigatório de cada tema fica em um único `SPECS/NNN-tema.md`; leia somente os temas aplicáveis. Não copie as SPECS completas para as entradas ou regras do Cursor.
- Cada `.cursor/rules/NNN-tema.mdc` contém descrição, escopo quando aplicável e referência à SPEC correspondente. Use `alwaysApply: false` nas regras temáticas; as restrições globais essenciais ficam nas entradas curtas.
- Os números 001–013 seguem a ordem dos temas no AGENTS original desta migração. Para cada nova feature ou tema independente, crie o par SPEC/regra com o maior número existente mais um, com pelo menos três dígitos. Acrescente-o ao final de `SPECS.md`; nunca renumere, reordene ou reutilize números. Correções de um tema existente ficam no próprio par.
- Preserve os papéis de `docs/PLAN.md`, `docs/PEDIDO.md`, `docs/GUIA.md` e `docs/STATUS.md`. SPECS organiza instruções existentes; não reescreve o plano nem autoriza ampliar o produto.
- `.gitignore`, `AGENTS.md`, `CLAUDE.md` e todo o conteúdo de `.cursor/` continuam formando o conjunto sincronizado. Mantenha regras de ignore no arquivo próprio.
- Ao editar entradas, regras ou demais itens sincronizados, execute `python scripts/sync_instructions.py`. O sincronizador pode incorporar os ponteiros das regras em bloco gerado; esse bloco deve permanecer curto e não conter as SPECS completas. Edite as fontes, não o bloco gerado.
- O watcher propaga alterações; hook de commit e CI rejeitam divergências. Preserve os scripts existentes. Use `python scripts/dev.py` somente quando desenvolvimento com watcher fizer parte do escopo; não inicie processos só para editar documentação.
- Se dois corpos divergirem, resolva a origem com `--source AGENTS.md`, `--source CLAUDE.md` ou `--source .cursor/rules/project.mdc`, conforme a fonte escolhida; nunca sobrescreva silenciosamente. Nesta migração, a fonte autorizada é exclusivamente `AGENTS.md`.
- A revisão é gerada pelo sincronizador: não copie uma revisão anterior nem invente o marcador. Mudanças no conteúdo de uma SPEC não precisam ser duplicadas nas entradas.
- Os hashes das regras textuais `.md` e `.mdc` normalizam quebras de linha para LF, assim como a leitura de seus corpos. Checkouts com LF ou CRLF devem produzir a mesma revisão; os demais arquivos adicionais mantêm o hash dos bytes originais.

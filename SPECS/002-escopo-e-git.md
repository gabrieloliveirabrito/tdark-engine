# 2. Escopo, autonomia e Git

- Antes de editar, identifique o subsistema responsável, o comportamento esperado, os critérios de aceite e os arquivos relevantes. Para mudanças arquiteturais ou multissistema, apresente um plano curto antes da implementação.
- Trabalhe em lotes pequenos e coerentes. Resolva primeiro a causa do defeito; não acrescente funcionalidades não solicitadas nem reestruture módulos alheios.
- Uma meta ampla deve ser decomposta em marcos verificáveis. Não transforme uma tarefa delimitada em um ciclo autônomo de melhorias indefinido.
- Preserve alterações existentes e compatibilidade dos projetos. Migrações incompatíveis, troca de engine gráfica, mudança de linguagem ou dependências estruturais exigem aprovação explícita.
- Trabalhe na branch `codex` nesta implementação. A comparação usa `development` e `codex`; não altere a implementação Claude nem misture versões sem pedido. Crie PR somente quando solicitado, em branch dedicada, deixando-a ativa. Não faça merge nem volte à base automaticamente.
- Não invente remotos, credenciais, resultados ou validações. Não reverta trabalho do usuário nem execute operações destrutivas sem autorização.
- Escreva código legível, idiomático e explícito; quando a formatação for autorizada, use rustfmt somente no escopo solicitado e ao final do lote. Evite funções monolíticas, duplicação e abstrações especulativas. Comente contratos, invariantes e decisões não óbvias, não cada linha.

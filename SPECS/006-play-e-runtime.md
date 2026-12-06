# 6. Editor, runtime e Play Mode

- Play executa no editor com o módulo de scripts já compilado/carregado. Não chame Cargo simplesmente ao pressionar Jogar.
- Compile scripts em segundo plano somente quando código ou manifesto relevante mudar. Cenas, transforms, materiais e assets não disparam compilação Rust. Agrupe eventos do watcher; preserve a última versão válida e apresente erros de compilação claramente.
- Mantenha a simulação de Play separada do estado autoral. Pause congela os sistemas dependentes do relógio de simulação. Stop descarta alterações temporárias; Aplicar cena/seleção é explícito, atômico e desfazível.
- Editor e jogo exportado compartilham os mesmos contratos de cena, física, gameplay e renderização. O executável independente é um alvo de distribuição separado, sem ferramentas editoriais desnecessárias.
- A API gráfica da aba Game pode diferir da API do editor, mantendo o jogo visível dentro dele. Um renderizador auxiliar sem janela é permitido, sem duplicar simulação, scripts ou áudio; não abra janela externa como solução automática.
- Troca de API deve respeitar a recriação de dispositivos e recursos necessários; não prometa hot swap instantâneo se a arquitetura não o permite.

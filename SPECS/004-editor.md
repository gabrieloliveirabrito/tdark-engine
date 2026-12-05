# 4. Editor profissional e experiência de desenvolvimento

- A interface deve privilegiar densidade de informação legível, consistência, precisão e rapidez de trabalho. Evite aparência de dashboard web, ornamentação desnecessária, controles dispersos e espaços desperdiçados.
- Preserve e refine viewport Scene/Game, hierarquia, inspector, biblioteca, console, profiler, docking e layout persistente. Organize comandos por contexto e forneça atalhos, tooltips e feedback claro.
- Inspector: Transform primeiro; componentes por categoria, com nomes humanos, unidades, limites, campos tipados, valores padrão e controles adequados. Nomes Rust completos, caminhos e metadados internos ficam em detalhes avançados.
- Objetos e componentes devem poder ser adicionados, removidos, duplicados e editados com comportamento previsível, validação e undo/redo. Alterações compostas devem ser atômicas quando possível.
- Biblioteca: distinguir Assets, Prefabs e Objetos programáveis; grid de miniaturas, busca, filtros, navegação por pastas e drag-and-drop. Não carregar ou decodificar toda a biblioteca para desenhar uma lista.
- Miniaturas geradas em fila de baixa prioridade, com cache invalidado apenas quando a fonte relevante mudar; não bloquear a UI nem competir desnecessariamente com o viewport.
- Ferramentas de transformação, materiais, terreno e vegetação devem ter indicação visual da ação, controles precisos e resultados consistentes com o runtime.
- Não exponha opções indisponíveis como ativas. Informe a capacidade ausente, API efetiva e motivo do bloqueio.
- Preserve localização e convenções de idioma do projeto; não misture rótulos ingleses e portugueses sem necessidade.

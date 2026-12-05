# Pedido consolidado

## Terreno, vegetação, vento e Game com API independente

- Integrar as 15 variantes de `grass-pack-lowpoly-game-ready`, preservando qualidade e licença. Demonstrar em cena separada de 128 × 128 m, com até 50 mil tufos.
- Oferecer escultura contínua, suavizar/nivelar, pintura PBR de solo e pintura/apagar/preencher vegetação. Persistir receitas determinísticas por setor, sem um objeto de cena por tufo.
- Validar apoio da base, bordas, inclinação, altitude, espaço para tronco/copa e permissão de interiores. Baixadas abertas são válidas; buracos estreitos e cavernas sem folga não. Revalidar após alterações e impedir plantio através de tetos ou em outro andar.
- Suportar aberturas reais no terreno e cavernas por malhas estáticas, com geometria e colisão coerentes. Escultura volumétrica fica fora desta entrega.
- Vento configurável no ambiente e alterável pela API durante Play, incluindo transições. Pausa congela o vento; alterações temporárias só persistem por Aplicar cena.
- A aba Game deve executar com Vulkan ou DX12 dentro do editor, inclusive quando a API dele for diferente. Um auxiliar offscreen pode renderizar; simulação, scripts e áudio permanecem únicos no editor. Não abrir janela externa nem compilar ao clicar em Jogar.
- Sem RT, calcular reflexos com SSR, planos e probes da cena. Com RT/Path Tracing, recortar folhas e manter vento, sombras e reflexos coerentes. Identificar APIs/técnicas reais e seus limites.
- Registrar capturas e medições de 0, 10 mil e 50 mil tufos, incluindo custos de vento, reflexos e transferência entre APIs. Não executar testes Rust sem pedido explícito.

Implemente `docs/PLAN.md` e acompanhe a cobertura em `docs/STATUS.md`.

- Mantenha Git, ignores econômicos e AGENTS/CLAUDE/Cursor sincronizados. Não crie PR sem pedido. Use código legível, buscas pequenas e testes somente quando solicitados.
- Engine e editor são ferramentas reutilizáveis; o jogo independente fica em `examples/tdark-sandbox`. Seu conteúdo fica em `Assets`, incluindo modelos, texturas, áudio, cenas e prefabs.
- A tela inicial cria projetos e abre recentes. A Biblioteca navega por Assets; primitivas ficam no menu Criar. Permita arrastar modelos para Scene.
- Ofereça abas Scene e Game, seleção confiável, ícones corretos e inspetor profissional: base/Transform primeiro, classe e componentes abaixo, com tipos e acesso ao código.
- Play deve executar dentro do editor, reutilizando código já carregado. Nunca compile ao clicar em Jogar. Atualize scripts Rust em segundo plano apenas quando mudarem; editar assets não compila Rust.
- Forneça acesso tipado a componentes/classes, chamadas de métodos e busca em parentes. Corrija a porta instável.
- Priorize modelos de qualidade e gráficos PBR/HDR, RT, DLSS/FSR e configurações com confirmação/rollback. Verifique DirectX e Vulkan com diagnóstico do suporte real.
- Demonstre reflexos reais e efeitos do ciclo dia/noite num sandbox FPS com assets gratuitos, licença registrada e qualidade visual. Registre fotos reais durante o trabalho.
- Reduza JSON desnecessário sem perder dados. Explique a arquitetura e o uso em português para quem não conhece Rust.

Este resumo complementa o plano original; os requisitos detalhados e o aceite permanecem em `docs/PLAN.md`.

## FPS armado e limites do mapa

- Integre o M4 com braços e animações de BarcodeGames e o Modern Tactical Soldier
  de ItsKrish7, fornecidos pelo usuário a partir do Sketchfab. Registre CC BY 4.0,
  autoria e as adaptações necessárias; preserve a qualidade dos modelos.
- Amplie o mapa e coloque bordas físicas para impedir a saída da área jogável.
- Ofereça na engine proteção reutilizável contra queda: quando Y ficar negativo
  demais, retorne o personagem ao SpawnPoint e zere a velocidade vertical.
- Faça o soldado perseguir o jogador e disparar, com animações, dano e recarga.

## Revisão solicitada

- Priorize Path Tracing com reflexos comprovados no jogo e reduza o ruído do RT.
  Exiba Vulkan/DX12 no título, API efetiva e limites no diagnóstico, estado de
  DLSS/FSR/FG, métricas reais de GPU e comparação de FPS. Trocar API deve ter
  um fluxo claro de reinício. Não simule dados indisponíveis.
- Use humanoide detalhado segurando um rifle semiautomático de qualidade,
  com licença verificada. Alinhe o raycast ao centro exato da câmera e da mira.
- Transforme a Biblioteca num explorador de arquivos; arraste objetos/modelos
  e prefabs para Scene. Criação direta fica na Hierarquia, em árvore, com
  recomendação de composição por bases como Living para NPCs.
- Complete o inspetor de componentes, incluindo LightingSource; melhore a
  organização visual e ofereça português e inglês.
- Mantenha o console do editor acessível com erros Rust. Não avance dia/noite
  com o jogo parado. Abrir outro projeto deve substituir a janela atual.
- Mostre o FPS do editor permanentemente e inicie sua janela maximizada.
  Permita destacar os painéis para janelas nativas e encaixá-los de volta.
- Separe a escolha da API do jogo da interface do editor, mantendo o editor
  em Vulkan. A prévia deve reutilizar scripts compilados e permitir trocar a
  API sem reiniciar o editor. Game embutida com outro renderer e a paridade
  real de RT/Path Tracing/DLSS no DirectX precisam de evidência própria.
- Preserve código legível e prepare branches `development` e `codex` para
  comparar esta implementação com uma versão futura do Claude.

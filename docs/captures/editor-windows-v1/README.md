# Editor: FPS, maximização, painéis e APIs

Execução real em Windows, RTX 4050 Laptop GPU, perfil dev com dependências
otimizadas. Não é benchmark: houve interação, variação no tamanho do viewport,
carregamento de assets e dois renderers disputando a mesma GPU.

- `launcher/01-inicio-projetos.png`: seletor de projetos maximizado, FPS visível.
- `editor/02-editor-vulkan.png`: editor em Vulkan e contador permanente.
- `editor/03-inspetor-nativo.png` e `04-inspetor-encaixado.png`: saída e retorno
  do Inspetor. A aba retorna à folha ativa e pode ser reorganizada.
- `editor/06-game-dx12.png` e `07-vulkan-e-dx12.png`: prévia do jogo em DX12,
  com scripts, arma e HUD, e editor em Vulkan no mesmo momento.
- `editor/dx12-report.json` e `dx12-runtime.log`: detecção DLSS/FSR e ausência
  de `BUFFER_BINDING_ARRAY`, necessária ao RT/Path Tracing desta integração.
  O campo de reconstrução solicitada não é prova de qualidade de imagem.
- `final/01-editor-maximizado.png`, `02-console-nativo.png`,
  `03-console-devolvido.png` e `04-play-com-fps.png`: versão final recompilada,
  painel nativo, fechamento com retorno da aba e FPS durante Play.
- `final/console-open-report.json`: diagnóstico com mais de uma janela nativa.

A primeira captura DX12 exibiu só o fundo durante a inicialização; a imagem
com o jogo foi confirmada depois. Os relatórios são snapshots, sem captura
completa de todos os instantes de diagnóstico. Houve custo alto de sombras
raster Ultra e timeouts de swapchain no editor na execução simultânea.
Desempenho, estabilidade e qualidade de todos os modos SR/FG seguem pendentes.
A prévia separada não implementa uma API diferente dentro da aba Game.

Validação por `python scripts/dev.py`, sem testes Rust e sem cargo clean.

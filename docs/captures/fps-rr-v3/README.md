# M4A1, mira e diagnóstico no editor

Capturas originais do renderer TDark, RTX 4050 Laptop, Vulkan.

- `01-manual.png`: M4A1 em primeira pessoa, 29/30 cartuchos e HUD com um acerto
  em um disparo. Um disparo central acertou em dois ciclos separados de Play.
- `02-manual.png`: painel com GPU/API, configuração DLSS Ray Reconstruction,
  confirmação do passe por timestamps e FPS do loop do editor. Contadores de
  quadros gerados e VRAM permanecem indisponíveis nesse caminho e não são
  substituídos por estimativas. O valor zero de RAM do módulo precisa ser
  corrigido na interface: o jogo compartilha o processo do editor.
- `03-manual.png`: noite às 01:19, relógio pausado. A cena é legível, mas ainda
  escura e com o céu claro demais para o horário. Não é qualidade final aprovada.

O rifle é semiautomático: um tiro por clique, carregador de trinta cartuchos.
O raycast recebe o raio central da câmera exibida. A conferência não cobre
todos os ângulos, distâncias, movimentos ou bordas dos colisores. Cliques
absolutos da automação com o mouse capturado mudaram a câmera numa tentativa;
esse disparo não foi contabilizado como ensaio de precisão com câmera fixa.

As janelas de ferramentas deixaram de disparar a arma durante a inspeção.
Após Parar, o horário retornou a 12:00 e permaneceu parado em observações
separadas; a edição temporária de noite não foi aplicada à cena persistida.

O humanoide ainda é um candidato em Assets, sem mãos integradas à arma nesta
cena. A hierarquia em árvore foi observada exibindo jogador, rig e arma como
parentes reais. A Biblioteca ainda precisa de melhor aproveitamento do espaço.

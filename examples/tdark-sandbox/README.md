# TDark Sandbox

Projeto Cargo independente, mantido em `examples` para demonstrar a API da engine.
O core e o editor não contêm as classes específicas deste jogo.

- `src/gameplay/monster.rs`: perseguição, linha de visão e distâncias configuráveis.
- `src/gameplay/ally.rs`: comportamento do aliado.
- `src/gameplay/door.rs`: definição da porta com junta.
- `src/gameplay/fps.rs`: rifle, recarga, disparo por raycast, alvos e HUD.
- `Assets/Scenes/fps.json`: cena inicial do campo de treino.
- `Assets/Scenes/reflections.json`: comparação controlada de reflexos fora da câmera.
- `Assets/Scenes/sandbox.json`: diagnóstico físico com primitivas.
- `Assets/Scenes/humanoid.json`: diagnóstico de skin, animação e passos.
- `Assets/Scenes/showcase.json`: galeria PBR com Flight Helmet original de alta resolução.

Abra esta pasta na tela inicial do editor. O código é compilado em segundo plano
quando muda; o Play usa o módulo já carregado dentro do editor. O botão Jogar
não inicia Cargo. Se o módulo ainda não estiver pronto, o editor informa isso.
Assets e cenas não precisam de compilação Rust. Erros ficam em `.tdark/build.log`.

As primitivas e o humanoide Kenney CC0 são fixtures de diagnóstico. A galeria
usa a geometria e as texturas originais do Flight Helmet CC0, sem simplificação.
Origem, commit e hashes estão em `Assets/flight-helmet/provenance.json`.
Execute `scripts/prepare_quality_showcase.py` para obter os assets e
`scripts/create_showcase_scene.py` para recriar a galeria. O ambiente final do
jogo, os personagens e o ajuste visual ainda estão em desenvolvimento.

O FPS usa o rifle e a caixa de munição originais CC0 da Poly Haven, com mapas
PBR de 2K, e os capacetes Khronos como alvos. Os hashes e as licenças ficam junto
dos arquivos. Consulte [os controles e os limites do FPS](../../docs/FPS.md).

`scripts/prepare_fps_scenes.py` adiciona ou atualiza as luminárias preservando
os outros objetos da cena existente. `--replace` recria as duas cenas inteiras
e descarta as edições salvas nelas; use somente para regenerar as fixtures.

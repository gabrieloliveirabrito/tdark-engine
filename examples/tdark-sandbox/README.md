# TDark Sandbox

Projeto Cargo independente, mantido em `examples` para demonstrar a API da engine.
O core e o editor não contêm as classes específicas deste jogo.

- `src/gameplay/monster.rs`: perseguição, linha de visão e distâncias configuráveis.
- `src/gameplay/ally.rs`: comportamento do aliado.
- `src/gameplay/door.rs`: definição da porta com junta.
- `src/gameplay/fps.rs`: rifle, recarga, disparo por raycast, alvos e HUD.
- `src/gameplay/soldier.rs`: soldado armado com perseguição, tiro, recarga e reaparecimento.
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

O FPS usa o M4 animado com braços de BarcodeGames e o Modern Tactical Soldier
de ItsKrish7, ambos CC BY 4.0. O soldado original é estático: o rig e os movimentos
de rifle foram adaptados do humanoide existente. A arena tem 96 × 96 m, muros,
coberturas e retorno ao SpawnPoint abaixo de Y = −12 m. Créditos e adaptações
estão em [ASSET-CREDITS.md](ASSET-CREDITS.md); hashes e licenças acompanham os
arquivos. Consulte [os controles e os limites do FPS](../../docs/FPS.md).

`scripts/prepare_sketchfab_fps.py` converte os pacotes fornecidos pelo usuário
usando Blender. `scripts/install_sketchfab_fps.py` conecta os modelos e as
durações reais dos clipes à cena e ao prefab, sem compilar Rust.

`scripts/prepare_fps_scenes.py` adiciona ou atualiza as luminárias preservando
os outros objetos da cena existente. `--replace` recria as duas cenas inteiras
e descarta as edições salvas nelas; use somente para regenerar as fixtures.

# FPS armado e recuperação ao spawn

Execução real do editor nativo e do módulo de jogo embutido em DirectX 12/raster,
após a calibração do socket e da origem aproximada do cano. O processo terminou
com código **0**; o relatório registrou **zero erros de pipeline**.

| Arquivo | Observação |
| --- | --- |
| `01-fps-approach.png` | Soldado percorre a arena pela navmesh. |
| `02-fps-enemy-fire.png` | Aproximação da pose de tiro; jogador já recebeu dano. |
| `03-fps-enemy-reload.png` | Recarga do inimigo após seis disparos. |
| `04-fps-enemy-defeated.png` | Soldado desativado após três acertos. |
| `05-fps-player-reload.png` | M4 com braços em recarga; HUD mostra 3/3 acertos e vida 40. |
| `06-fps-spawn-recovery.png` | Após edição de Y para −30, jogador volta ao spawn em `[0, 0.923, 14]`. |
| `07-fps-world-border.png` | Edição de X para 60 é contida em aproximadamente X = 45,17, dentro dos muros. |
| `08-fps-arena-96m.png` | Vista geral da arena ampliada, quatro bordas e coberturas. |

`fps-report.json` contém posições, vida e contadores reais. A perseguição chegou
a aproximadamente 14,7 m. A vida caiu de 100 para 90 e depois 40. O inimigo
recebeu três tiros de 35 pontos, morreu e reapareceu. O contador de recuperação
de queda passou para 1. A velocidade vertical foi reinicializada ao retornar
ao spawn; a contenção horizontal considera o raio do personagem.

O protocolo `--capture-fps-combat` controla a câmera, pausa temporariamente
para aproximar poses e faz duas edições temporárias no Play. Não salva essas
edições na cena nem configurações de vídeo. As imagens foram capturadas pela
própria engine. `scripts/dev.py` agora encaminha argumentos para o editor,
mantendo a sincronização de instruções durante o desenvolvimento; esta série
final usou o executável já compilado com `--backend dx12`.

Limites: não é benchmark e houve outras janelas do editor/runtime abertas.
Não houve testes Rust, avaliação auditiva, revisão noturna ou validação de RT,
DLSS e Frame Generation. O backend informou RT indisponível em DX12; o protocolo
solicitou raster. O cenário ainda é de treino; exposição, mãos/equipamento e
transições do rig adaptado merecem refinamento artístico. O socket mantém
o vínculo animado, com um deslocamento calibrado para a pose de tiro; não há
IK completa das mãos. A posição do cano usada pelo tiro é aproximada.

# Reflexos após corrigir a acumulação

Quatro capturas originais da RTX 4050 Laptop em Vulkan, inspecionadas visualmente.
O protocolo manteve a câmera em `(0; 1,65; 4)`, pausou a simulação e desligou
SR, Frame Generation, bloom e exposição adaptativa. Nenhum pipeline apresentou
erro; o relatório registra zero pipelines pendentes em cada captura.

| Imagem | Observação |
| --- | --- |
| `01-reflections-raster.png` | Espelho sem os objetos atrás da câmera. |
| `02-reflections-realtime.png` | Capacete e marcador refletidos; ruído ainda forte. |
| `03-reflections-reference.png` | Capacete e marcador refletidos, com superfície muito mais estável que em v1. |
| `04-reflections-no-objects.png` | Os dois objetos desapareceram após desativá-los. |

A correção evita sobrescrever transforms com valores idênticos. Isso permite
ao path tracer acumular amostras com a câmera parada. A melhora é visualmente
clara no modo de referência; não é uma medição de desempenho nem resolve o
ruído do modo de tempo real. O modo de referência parado não representa a
qualidade de um jogo em movimento. As imagens não receberam edição.

Para reproduzir com o editor já compilado:

```powershell
target/debug/tdark-editor.exe --project examples/tdark-sandbox --scene examples/tdark-sandbox/Assets/Scenes/reflections.json --backend vulkan --capture-reflections --capture-dir docs/captures/reflections-v2
```

O protocolo não salva suas mudanças temporárias na cena ou nas configurações.

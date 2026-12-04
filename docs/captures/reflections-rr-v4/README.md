# Reflexos e redução de ruído com DLSS Ray Reconstruction

Capturas originais do TDark na RTX 4050 Laptop, Vulkan. O processo concluiu com
código zero, incluindo a finalização NGX. A câmera permaneceu em `(0; 1,65; 4)`.
O relatório registra zero pipelines pendentes e nenhum erro nas cinco etapas.

| Imagem | Observação visual |
| --- | --- |
| `01-reflections-raster.png` | Sem capacete ou marcador no espelho. |
| `02-reflections-realtime.png` | Reflexos presentes com ruído forte no piso e no espelho. |
| `03-reflections-ray-reconstruction.png` | Os mesmos reflexos, com redução clara do ruído. |
| `04-reflections-reference.png` | Path Tracing acumulado mostra capacete e marcador. |
| `05-reflections-no-objects.png` | Objetos desapareceram após serem desativados. |

O relatório confirmou execução do passe `render/dlss_ray_reconstruction` por
timestamps GPU, com média suavizada de aproximadamente **5,80 ms** na amostra
registrada. O passe de iluminação Solari mediu cerca de **2,46 ms** nessa etapa.
São tempos de passes desta execução, não utilização percentual da placa ou
benchmark geral de FPS. Não devem ser somados indiscriminadamente a passes
aninhados. A reconstrução usou resolução nativa para isolar a redução de ruído;
essa comparação não mede ganho de FPS por upscaling.

As imagens foram inspecionadas visualmente e não receberam edição. A melhora
com denoising é clara nesta câmera parada. Ainda falta avaliar movimento,
desoclusões, a cena FPS e a precisão visual em outros materiais. O Path Tracer
de referência continua sendo um caminho de acumulação, sem o denoiser RR.

Reproduzir com o editor compilado com `--features dlss-rr` e DLLs preparadas:

```powershell
target/debug/tdark-editor.exe --project examples/tdark-sandbox --scene examples/tdark-sandbox/Assets/Scenes/reflections.json --backend vulkan --capture-reflections --capture-dir docs/captures/reflections-rr-v4
```

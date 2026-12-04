# Comparação visual de reflexos

Capturas reais na RTX 4050 Laptop, backend Vulkan. A câmera permaneceu em
`(0; 1,65; 4)` e olhou para a superfície metálica à frente. O capacete e o
marcador vermelho ficaram atrás da câmera, fora da imagem direta.

| Captura | Observação visual |
| --- | --- |
| `01-reflections-raster.png` | Superfície reflete o ambiente, sem capacete ou marcador. |
| `02-reflections-realtime.png` | Capacete e marcador aparecem no reflexo com RT. |
| `03-reflections-reference.png` | Os mesmos objetos aparecem com path tracing. |
| `04-reflections-no-objects.png` | Após remover os objetos, ambos desaparecem do reflexo. |

As quatro imagens foram inspecionadas visualmente. O relatório registra a mesma
posição da câmera, ausência de erros de pipeline e redução de 29 para 22 malhas
registradas para RT no controle negativo. A captura automática registra dados;
não emite uma aprovação visual por conta própria.

Isso comprova reflexos de geometria fora da câmera neste cenário Windows/Vulkan.
Há ruído forte, especialmente no path tracer de referência. Essa qualidade ainda
precisa de trabalho de acumulação/denoising; as imagens não são apresentadas como
qualidade final de jogo. DLSS, FSR e Frame Generation foram desligados para isolar
a comparação. Os arquivos originais não receberam edição.

Reproduzir após compilar o editor:

```powershell
target/debug/tdark-editor.exe --project examples/tdark-sandbox --scene examples/tdark-sandbox/Assets/Scenes/reflections.json --backend vulkan --capture-reflections --capture-dir docs/captures/reflections-v1
```

As alterações durante o protocolo são temporárias. A cena e as configurações
gráficas persistidas do usuário não são salvas pelo protocolo.

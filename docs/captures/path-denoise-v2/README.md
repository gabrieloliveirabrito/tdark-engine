# Path Tracing: acumulação e filtro de exibição

Execução Windows/Vulkan na RTX 4050 Laptop, com câmera fixa e simulação pausada.
O protocolo nativo finalizou com código zero, seis PNGs e zero erros de pipeline.

- `04-reflections-reference-raw.png`: quatro amostras por quadro, sem filtro.
- `05-reflections-reference-denoised.png`: quatro amostras por quadro, filtro
  à-trous com geometria, material e luminância, após tempo de acumulação equivalente.
- `06-reflections-no-objects.png`: controle negativo sem personagem e marcador.

A inspeção visual identificou redução do granulado no piso e preservação maior
dos detalhes do personagem do que na tentativa anterior. O JSON `noise-roi.json`
registra duas regiões planas e o resíduo médio de alta frequência, em luminância
de 8 bits: aproximadamente 0,294 → 0,146 no piso refletido e 0,507 → 0,172 no piso
em primeiro plano. São medidas dessas regiões, não uma nota global de qualidade
nem uma medição de FPS. Contornos e materiais complexos ainda podem apresentar
ruído ou suavização; a filtragem não substitui amostragem nem DLSS RR.

O protocolo mantém `visual_assessment` como pendente no relatório automático:
ele não aprova imagens sozinho. A avaliação humana assistida está registrada aqui.

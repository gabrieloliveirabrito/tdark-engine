# Iteração gráfica e editor

`01-manual.png`: captura real do editor Windows, com a cena de diagnóstico,
abas Scene/Game, ícones vetoriais na hierarquia, cubo selecionado e campos
X/Y/Z alinhados no inspetor. Gerada pelo atalho F9, sem edição da imagem.

O build de desenvolvimento terminou nesta etapa. A janela reportou Vulkan na
RTX 4050 Laptop e detecção de DLSS/FSR/RT. A captura mostra rasterização com
reconstrução DLSS solicitada; não comprova Frame Generation ou Ray Tracing.
O build do código do sandbox foi iniciado automaticamente em segundo plano.
Testes não foram executados. A cena de primitivas é um diagnóstico físico;
o cenário visual com modelos de qualidade continua pendente.

`02-manual.png`: Ray Tracing Realtime confirmado pela interface na RTX 4050,
com objetos novamente visíveis e iluminação por raios. O ruído observado motivou
os controles de qualidade e ReSTIR do lote seguinte. Esta captura não comprova
Frame Generation.

`03-manual.png`: Flight Helmet original, com texturas PBR de alta resolução,
carregado na galeria separada. Sem simplificação da malha ou das texturas.
Origem, commit, hashes e CC0 ficam em `examples/tdark-sandbox/assets/flight-helmet`.

`04-manual.png`: mesma galeria em Play com a aba Game e câmera do jogador.
O runtime próprio do projeto iniciou após a conclusão do primeiro build.
Alternar para Scene durante o Play restaurou a câmera de desenvolvimento.
As áreas escuras e o ruído desta iteração ainda precisam de ajuste de iluminação.

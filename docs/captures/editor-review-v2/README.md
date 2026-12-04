# Seleção e prefabs no editor nativo

O protocolo opt-in `--capture-editor-review` abriu a cena FPS em Vulkan, selecionou
o Flight Helmet e abriu a pasta de prefabs. As duas capturas mostram os polígonos
e os eixos sobre RT e Path Tracing, sem serem apagados pela iluminação. O grid
mostra uma miniatura gerada do modelo do prefab, seu nome de raiz e o tipo Prefab.

O relatório registra seis malhas auxiliares, cinco visíveis, e zero erros de
pipeline nos dois modos. As malhas auxiliares são excluídas do Ray Tracing.
A execução terminou com código zero. O enquadramento deste protocolo está próximo
e corta a parte superior do capacete; comprova a composição da seleção, sem
representar aprovação de enquadramento ou qualidade geral da cena.

Miniaturas usam geometria e cores/texturas do asset em uma rasterização pequena
na CPU. Não constituem uma renderização PBR/RT e não reproduzem animações.

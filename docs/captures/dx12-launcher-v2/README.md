# DirectX 12 e projetos recentes

Editor Windows executado com DXC v1.10.2611 junto do binário, na RTX 4050 Laptop.
A execução terminou com código zero e gerou a foto da tela de recentes, incluindo
o botão Remover da lista. O botão altera o histórico; não remove pastas.
Nenhuma entrada real foi removida durante a revisão.

O relatório de capacidades confirmou DX12, DLSS, DLSS Frame Generation e FSR
disponíveis. Isso é detecção, sem comprovar geração de quadros ou todos os modos
de reconstrução. RT e Path Tracing continuam indisponíveis porque falta
BUFFER_BINDING_ARRAY no backend wgpu DX12 usado; com DXC, EXPERIMENTAL_RAY_QUERY
já não está na lista de capacidades ausentes. Os avisos do Solari registram essa
limitação. O launcher não tem cena 3D ativa, portanto não testa qualidade de DLSS.

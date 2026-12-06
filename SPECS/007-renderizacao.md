# 7. Renderização e qualidade gráfica

- Priorize uma base PBR coerente: materiais, normal maps, roughness, metallic, emissivos, iluminação, sombras, exposição e tone mapping. Preserve espaços de cor e unidades apropriados.
- Vulkan e DirectX 12 devem compartilhar contratos de cena, materiais e configurações. Mantenha matriz de capacidades efetivamente suportadas por backend, adaptador e SDK; paridade é objetivo, não alegação automática.
- Não trate limitações do wgpu, Bevy ou Solari como defeito de GPU sem evidência. Se um requisito fundamental não for suportado, documente a incompatibilidade e proponha alternativas; não troque o renderizador ou mantenha forks extensos sem aprovação.
- Reflexos raster devem usar técnicas adequadas, como SSR, planos ou probes locais, conforme o caso. Cubemap do céu e brilho especular não comprovam reflexos dinâmicos; documente também as limitações de SSR e probes.
- RT em tempo real deve buscar estabilidade temporal em câmera e objetos em movimento, preservação de detalhes e resposta coerente da iluminação. Avalie amostragem, reprojeção, motion vectors, profundidade, normais, materiais, rejeição de histórico, desoclusão e denoising conforme a técnica utilizada.
- PT deve manter acumulação válida, invalidar histórico quando necessário e oferecer denoising adequado. Diferencie modo progressivo de referência e modo interativo. Ruído excessivo, ghosting, borramento e cintilação são defeitos a registrar, não qualidade aceitável por padrão.
- Não aumente apenas samples por pixel para mascarar ruído sem medir o custo. Avalie soluções temporais/espaciais e técnicas de amostragem suportadas antes de alterar a arquitetura.
- DLSS Super Resolution, Ray Reconstruction, Frame Generation e FSR são capacidades distintas. Exponha modos efetivamente integrados, dependências e combinações válidas. FSR não é exclusivo de GPU AMD; use detecção real, não fabricante isolado.
- Diferencie FPS renderizado e apresentado quando houver Frame Generation. Não confunda ganho de FPS por upscaling com validação de RT, RR ou PT.
- Use cache de shaders/pipelines, preparação assíncrona e gerenciamento de recursos compatíveis com a API. Não bloqueie a UI em carregamentos evitáveis. Registre falhas, fallback explícito e técnica efetivamente utilizada.

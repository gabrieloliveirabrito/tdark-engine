# 10. Assets, desempenho e distribuição

- Preserve modelos originais e crie derivados otimizados: LODs, mipmaps, compressão de texturas, simplificação de colisores e formatos de runtime quando aplicável. Não reduza qualidade indiscriminadamente.
- Importe de forma assíncrona quando possível; mostre progresso, erros e cancelamento adequado. Cacheie resultados por conteúdo/configuração e evite importações repetidas. Não bloqueie a interface ao carregar um modelo complexo.
- Considere Poly Haven, ambientCG, Sketchfab e fontes legítimas; verifique a licença de cada asset, atribuição e redistribuição. Não dependa de serviços pagos de geração de modelos sem autorização. Mantenha conteúdo de demonstração no projeto independente.
- Meça antes de otimizar: tempos de CPU/GPU, frame time, percentis de latência, picos, RAM, VRAM, tempo de carregamento e custo dos passes quando disponíveis. A RTX 4050 de 6 GB é referência de desenvolvimento, não garantia de desempenho universal.
- Investigue engasgos por shader/pipeline compilation, upload de assets, pressão de VRAM, skinning, atualização de estruturas RT, sincronização e alocações. Não atribua quedas de FPS somente a polígonos sem evidência.
- A meta de leveza é reduzir dependências, inicialização e footprint do runtime sem sacrificar qualidade. Compare tamanho de editor, runtime e assets separadamente; use a mesma cena e configuração ao comparar desempenho.
- Distribua apenas executáveis, bibliotecas nativas, shaders, conteúdo e licenças necessários. Não inclua target, caches de compilação, ferramentas editoriais ou SDKs completos no pacote do jogo. Valide dependências reais em ambiente limpo quando solicitado.
- Não remova Option<T>/Some por suposta perda de desempenho. Preserve segurança, semântica e legibilidade; alterações de representação exigem justificativa ou medição.

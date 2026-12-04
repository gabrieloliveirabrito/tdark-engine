# DirectX 12 e arraste de assets

`01-manual.png` foi gerada pelo editor após arrastar `FlightHelmet.gltf` da
Biblioteca para a posição escolhida na cena. O objeto apareceu na hierarquia,
foi selecionado e recebeu posição aproximada (9,09; 0; 1,91). O inspetor mostra
Transform antes da classe. A inserção é uma edição de validação ainda não salva;
não foi adicionada à cena física persistida.

`render-report.json` é uma cópia do relatório real de execução na RTX 4050 Laptop:
backend **Dx12**, DLSS disponível, reconstrução solicitada **Dlss · Quality**,
54 pipelines prontos e nenhum erro de pipeline no instante coletado. FSR e
Ray Tracing não foram expostos por esse caminho atual da engine. Isso não é uma
afirmação de que a placa não possui hardware de Ray Tracing. O caminho Vulkan
anterior expôs os dois recursos e renderizou a cena com RT.

A primeira tentativa de DirectX ainda inicializou Vulkan, devido ao hook de
inicialização manual da dependência; não é contada como validação de DirectX.
O patch documentado em `vendor/README.md` corrige a seleção do backend.

Esta etapa não valida Frame Generation ou reflexos de objetos fora da câmera.
O tamanho de malhas glTF no inspetor ainda usa uma aproximação; o cálculo de
dimensões importadas precisa ser ampliado.

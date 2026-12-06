# FPS: primeira execução integrada

Capturas reais do editor nativo com os dois modelos solicitados, em Vulkan.
O modo Path Tracing persistido no perfil estava ativo e produziu ruído durante
o movimento. Esta série não representa a revisão visual final.

`fps-report.json` registra perseguição de aproximadamente 14,1 m, vida do
jogador de 100 para 90 e depois 40, derrota do soldado após três acertos,
recarga, reaparecimento, recuperação ao spawn após edição para Y = −30 e
contenção horizontal. O limite X/Z desta série ainda era ±47 m.

O protocolo controla a câmera e faz edições temporárias no Play; não salva a
cena. Não houve testes Rust ou avaliação auditiva. A revisão mais recente está
em `../fps-combat-v4/`.

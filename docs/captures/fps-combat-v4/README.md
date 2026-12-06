# FPS: tentativa após calibração do socket

Tentativa nativa Vulkan com o rifle do inimigo calibrado para apontar para +Z
na pose de disparo e origem visual do tiro aproximada ao cano. A biblioteca
do jogo compilou com sucesso.

A janela parou de responder e registrou repetidamente `Couldn't get swap
chain texture: Timeout` enquanto havia outras sessões do editor/runtime.
Somente esta instância foi encerrada; o protocolo não foi concluído. A imagem
parcial de disparo não comprova a revisão visual final e não deve substituir
a série funcional anterior. Não houve testes Rust nesta tentativa.

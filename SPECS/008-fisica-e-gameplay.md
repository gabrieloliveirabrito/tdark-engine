# 8. Física, gameplay e interatividade

- Preserve Rapier a 60 Hz com interpolação visual. Não vincule a simulação ao FPS apresentado nem duplique passos físicos por causa de múltiplos viewports.
- Corpos rígidos, colisores, sensores, constraints, contatos, forças, impulsos, raycasts e sweeps devem ter unidades e filtros consistentes. Use CCD quando necessário e mantenha configurações de massa, atrito, restituição e amortecimento acessíveis.
- Priorize interação ambiental inspirada em Control: manipulação, telecinese, arremesso, impacto, portas articuladas e fragmentação controlada. Separe mecanismos reutilizáveis da lógica particular do jogo.
- Não deixe colisores, corpos, listeners ou referências órfãos quando um objeto morre, desaparece, é removido ou troca de cena. Respawn deve reconstruir ou reativar recursos exatamente uma vez.
- Controlador de personagem, câmera, animações, armas e interações devem responder de forma previsível. Valide pontos de contato, obstáculos, alcance e feedback; não confunda alteração visual com mudança física.
- Destruição e fragmentação precisam de limites configuráveis, reutilização de recursos e descarte controlado de detritos. Não anuncie destruição estrutural ou volumétrica onde houver apenas troca de malha.

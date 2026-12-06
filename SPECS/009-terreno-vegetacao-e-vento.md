# 9. Terreno, vegetação e vento

- Escultura de terreno: pincel com raio, força, falloff e indicação de superfície; elevar e rebaixar devem funcionar de forma contínua e previsível. Agrupe cada gesto em operação desfazível. Atualize apenas setores afetados e bordas dependentes.
- Valide vegetação na superfície realmente atingida: apoio de toda a base, bordas, inclinação e espaço para base, tronco e copa conforme a espécie. Altura Y isolada não determina validade; baixadas abertas podem ser adequadas, buracos estreitos não.
- Pintar, preencher, regenerar e revalidar usam o mesmo validador. Não atravesse terreno, paredes ou tetos para plantar em superfícies ocultas; mantenha máscaras distintas para superfícies sobrepostas e espécies externas fora de cavernas por padrão.
- Alterar alturas, aberturas, suporte ou obstruções revalida incrementalmente os setores alcançados pela planta. Nunca transfira automaticamente uma planta para outro andar. Desfazer restaura a edição e sua distribuição.
- Aberturas devem corresponder entre renderização, física, navegação, consultas de superfície e RT. Cavernas por malhas exigem geometria e colisores triangulares coerentes; não anuncie escultura volumétrica sem implementá-la.
- Vento é configuração reutilizável do ambiente e pode mudar pela API do jogo durante Play. Compartilhe tempo e deformação entre imagem, sombras, movimento e reflexos conforme suporte do backend; pause junto da simulação. Persistir alterações de Play exige Aplicar cena explícito.
- Compartilhe malhas, materiais e distribuição por setores; use instancing, culling, LOD e distância de renderização por espécie. Não crie um objeto persistente por tufo nem regenere toda a floresta ao editar um setor.
- Preserve a geometria-fonte e as licenças dos modelos. Distribuição, densidade, variação de escala, rotação e espécies devem ser controláveis e reproduzíveis.

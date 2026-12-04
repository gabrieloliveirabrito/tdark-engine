# Objetos reutilizáveis e personagens armados

Um prefab é um conjunto de objetos salvo em Assets para reutilizar. Ele guarda
a raiz, seus filhos e os componentes. Arrastá-lo da Biblioteca para Scene cria
uma nova instância com IDs próprios. Os vínculos internos de pai, junta,
navegação, Animator e BoneSocket são atualizados para os novos IDs.

Selecione a raiz na Hierarquia e use **Salvar objeto e filhos como prefab** no
inspetor. O editor cria um arquivo em `Assets/Prefabs`, sem sobrescrever outro
arquivo com o mesmo nome. Referências a objetos fora da seleção precisam ser
removidas ou incluídas no conjunto; o editor informa o objeto que falta.
Referências arbitrárias guardadas em propriedades de classes do jogo ainda
não têm um contrato de remapeamento automático. As instâncias são cópias dos
dados salvos, sem propagação automática de alterações futuras do prefab.

O menu Criar da Hierarquia também oferece **Living / NPC**. Living guarda vida
e velocidade. É a base recomendada para um personagem; a classe do projeto
acrescenta o comportamento, como o reaparecimento dos alvos do FPS.

O exemplo `Assets/Prefabs/Characters/ArmedSoldier.prefab.json` contém:

- Uma raiz com Living e a classe Target do jogo.
- Um modelo humanoide com rig e Animator.
- O M4A1 ligado ao socket `WeaponR` da mão.
- Um filho com o colisor do personagem.

**BoneSocket** liga um modelo a um osso nomeado de outro objeto. O Transform
do objeto ligado representa o ajuste local na mão. A arma acompanha a pose do
rig depois da animação. O arquivo `M4A1-grip.glb` mantém a geometria original,
mas usa um pivô na empunhadura para esse encaixe. Essa ligação é visual; um
colisor acrescentado à arma ainda não recebe a pose do osso na simulação física.

A renderização normal deforma o personagem na GPU. Para RT, o desktop prepara
uma malha correspondente na CPU, incluindo pesos dos ossos e expressões de
morph, e a entrega ao renderer de raios. Poses inalteradas reutilizam a malha.
O custo desse caminho precisa ser medido antes de criar grandes multidões.

O modelo original repetia a lista inteira de vértices em cada um dos vinte
materiais. A versão de uso reduz essa repetição de **1.739.140 para 86.957
vértices referenciados pelas primitivas**, preservando **159.638 triângulos**,
cinco animações, texturas e 34 expressões faciais. Isso economiza memória sem
reduzir a geometria ou a resolução das imagens. O arquivo original permanece
junto da versão otimizada, com hashes e o relatório de conversão.

Os scripts de preparação ficam no sandbox. Não fazem parte das regras do core.
Editar modelos, texturas ou prefabs deve recarregar o conteúdo no editor sem
executar Cargo; mudanças nos scripts Rust continuam usando o build do módulo
em segundo plano. A revisão nativa deste novo lote está em andamento.

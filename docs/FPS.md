# Campo tático FPS

Abra `examples/tdark-sandbox` no editor. A cena inicial é `Assets/Scenes/fps.json`.
Espere o módulo de scripts ficar disponível e pressione F5 para iniciar.
O jogo executa dentro do editor; Play não recompila Rust.

| Controle | Ação |
| --- | --- |
| Clique na imagem da aba Game | Capturar o mouse e controlar a mira |
| WASD | Andar |
| Mouse | Olhar |
| Botão esquerdo | Disparar |
| R | Recarregar |
| Space | Saltar |
| Escape | Liberar o mouse |
| F5 | Jogar ou parar |
| F6 | Pausar ou continuar |
| F9 | Salvar uma captura |

A cena usa o M4 com braços e animações do pacote **M4 - FPS Weapon Animations
Pack (v.1)**, de BarcodeGames, com trinta cartuchos e cento e cinquenta de
reserva. O M4A1 anterior permanece no projeto como arma de mundo do inimigo.
Cada clique dispara um tiro, com intervalo mínimo de 0,2 segundo. Cada disparo usa um
raycast a partir da câmera, desconta munição e pode causar dano ao primeiro
alvo atingido. O raio agora vem do centro da câmera exibida, incluindo sua
posição interpolada, em vez de reconstruir a origem separadamente na física.
A recarga animada leva cerca de 3,63 segundos, ou 3,8 segundos com o carregador
vazio; as durações vêm do GLB convertido. Saque, disparo e recarga são clipes
reais do modelo. Os alvos reaparecem após quatro segundos. O HUD mostra vida,
munição, reserva, acertos e disparos reais da simulação.
Essas regras estão em `src/gameplay/fps.rs`, no projeto do jogo.

A arma é filha do rig de mira, que pertence ao jogador. O código procura o
componente Living nos pais e chama métodos tipados da classe Rifle e dos
componentes. O core fornece esses mecanismos sem conter regras de tiro.

O **Modern Tactical Soldier**, de ItsKrish7, usa a malha e as texturas originais.
O pacote não contém rig ou animações: foi necessário ajustar um esqueleto,
transferir pesos e adaptar os movimentos de rifle do humanoide já existente.
O inimigo detecta o jogador até 65 m, persegue pela navmesh e dispara até 22 m.
Obstáculos interrompem visão e tiro; depois de perder contato, ele procura a
última posição vista por cinco segundos. Atira a cada 0,65 segundo, causa dez
pontos de dano e recarrega depois de seis disparos. Caminhada, disparo e recarga
selecionam clipes diferentes. A arma de mundo segue o socket `WeaponR`.
O jogador reaparece após três segundos quando morre; o soldado, após quatro.
Essas regras ficam em `src/gameplay/soldier.rs` e `src/gameplay/fps.rs`.

Os dois modelos do Sketchfab são **CC BY 4.0**; autoria, fontes e modificações
estão em [ASSET-CREDITS.md](../examples/tdark-sandbox/ASSET-CREDITS.md). As caixas
Poly Haven, os capacetes Khronos e o M4A1 de mundo continuam com suas licenças
anteriores. Não houve simplificação das malhas. O cenário ainda usa arquitetura
simples de treino. Faltam sons de tiro e acabamento do ambiente; mãos, equipamento
e transições do rig adaptado ainda precisam de refinamento artístico.

A arena cresceu de **32 × 32 para 96 × 96 m**, com quatro muros de quatro metros,
coberturas e iluminação adicional. Os limites X/Z ficam dentro dos muros e
consideram o tamanho do collider, para manter o corpo inteiro na área jogável.
A névoa acompanha a dimensão do terreno para não esconder a arena ampliada.

**Proteção contra queda:** selecione Terrain → Limites do mundo. No FPS, quando
o centro do personagem fica abaixo de **Y = −12 m**, a engine o devolve ao
SpawnPoint e zera a queda. O SpawnPoint marca a posição dos pés; a altura do
collider é acrescentada ao reposicionar. Sem SpawnPoint, usa a posição inicial.
NPCs retornam à própria posição inicial. A proteção é opcional e serializada
na cena como `world_bounds`; cenas antigas sem esse campo mantêm seu comportamento.
Ela se aplica a corpos Character e não funciona como coletor de objetos dinâmicos.

A reprodução de animações agora permite clipes executados uma vez e reinício
do mesmo clipe, sem recriar o modelo a cada disparo. O tempo pertence à simulação,
inclusive quando o Play é pausado. Editar esses dados durante o Play continua
temporário até usar Aplicar cena ou Aplicar seleção.

O relógio percorre um dia em quatro minutos. Foram acrescentadas luminárias
e exposição adaptativa para enfrentar a noite excessivamente escura observada
na primeira sessão. A revisão diurna do novo mapa está em `captures/fps-combat-v5`;
a revisão noturna da arena ampliada permanece pendente. O módulo
de exposição pode ser desligado nas configurações do projeto; com ele ativo,
o controle de exposição fixa fica desabilitado. A comparação automatizada de
reflexos desliga a adaptação para manter as imagens comparáveis.

Para examinar reflexos, use Vulkan e `Assets/Scenes/reflections.json`. A série
[reflections-v1](captures/reflections-v1/README.md) já mostra geometria atrás da
câmera aparecendo no espelho e desaparecendo no controle negativo. Isso não
comprova a qualidade final nem o desempenho de todos os modos gráficos.

Editar Rust recompila somente o módulo de scripts em segundo plano. Assets e
cenas não iniciam Cargo. A recarga do módulo preserva os dados da cena, mas
reinicia o estado privado do código, como contadores internos do FPS; essa
limitação ainda precisa de migração de estado.

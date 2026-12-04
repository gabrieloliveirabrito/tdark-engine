# Campo de treino FPS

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

A cena atual usa o M4A1 em modo semiautomático, com trinta cartuchos e cento e
cinquenta de reserva. O rifle anterior foi preservado como asset de referência.
Cada clique dispara um tiro, com intervalo mínimo de 0,2 segundo. Cada disparo usa um
raycast a partir da câmera, desconta munição e pode causar dano ao primeiro
alvo atingido. O raio agora vem do centro da câmera exibida, incluindo sua
posição interpolada, em vez de reconstruir a origem separadamente na física.
A revisão nativa de precisão ainda está pendente. A recarga leva 1,6 segundo. Os alvos reaparecem após quatro
segundos. O HUD mostra munição, reserva, acertos e disparos reais da simulação.
Essas regras estão em `src/gameplay/fps.rs`, no projeto do jogo.

A arma é filha do rig de mira, que pertence ao jogador. O código procura o
componente Living nos pais e chama métodos tipados da classe Rifle e dos
componentes. O core fornece esses mecanismos sem conter regras de tiro.

O M4A1 é CC0 de nisu / 3DModelsCC0, convertido sem simplificação a partir do
FBX publicado no OpenGameArt. As caixas são CC0 da Poly Haven; os capacetes
são CC0 do Khronos. As texturas PBR e a geometria foram preservadas. A arena
ainda usa formas simples para testar movimento e iluminação. Faltam ambiente
final, braços animados, animação do ferrolho, sons de tiro e refinamento visual.

O relógio percorre um dia em quatro minutos. Foram acrescentadas luminárias
e exposição adaptativa para enfrentar a noite excessivamente escura observada
na primeira sessão. A validação visual dessa mudança está pendente. O módulo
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

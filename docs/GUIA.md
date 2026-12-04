# Entendendo o TDark

O TDark tem duas partes: a ferramenta para criar jogos e o jogo que usa essa ferramenta. Uma mudança no perseguidor do sandbox deve ficar no jogo; não deve transformar o perseguidor em uma regra obrigatória para todos os jogos feitos com a engine.

O **editor** é a janela onde você monta a cena, seleciona objetos e altera propriedades. A aba **Scene** usa uma câmera livre para trabalhar. A aba **Game** usa a câmera do jogador. **Play** executa uma cópia temporária da cena; Parar descarta essa execução. Para guardar uma alteração feita durante o jogo, use Aplicar cena ou Aplicar seleção.

O **core** é a caixa de ferramentas compartilhada: terreno, física, movimento, áudio, navegação e dados de cena. Ele não deve conter as regras de um FPS específico. A pasta `crates/desktop` contém a interface e a renderização. `crates/services` contém os serviços de rede. Em Rust, uma *crate* é uma biblioteca ou programa que pode ser compilado separadamente.

O **sandbox**, em `examples/tdark-sandbox`, é um projeto de jogo independente. Suas regras ficam em `src`. Por exemplo, `src/gameplay/monster.rs` define como o perseguidor decide um alvo. O editor deve mostrar esse tipo e permitir abrir sua definição. Isso facilita descobrir de onde uma propriedade ou comportamento veio.

**Assets** são os arquivos de conteúdo: modelos 3D, texturas, sons e cenas. As cenas ficam em `Assets/Scenes`. Uma cena guarda quais objetos existem, onde estão e quais componentes possuem. O código Rust e o manifesto `Cargo.toml` ficam fora de Assets porque são o código e a configuração de compilação do jogo.

A **Biblioteca** deve mostrar os arquivos de Assets, com navegação por pastas. Um modelo GLB costuma conter malhas, materiais e texturas no mesmo arquivo. Um glTF pode depender de imagens e arquivos `.bin` ao lado dele: mantenha esse conjunto junto. Arrastar um modelo para Scene cria uma instância dele; não altera o arquivo original. Criar cubos e outras primitivas fica no menu Criar.

Um **componente** é uma função ou propriedade que um objeto possui. Transform guarda posição, rotação e escala. Collider descreve a forma usada pela física. Living guarda vida e movimento. A classe do jogo combina esses componentes com suas próprias regras. O vínculo *parent* organiza objetos em uma hierarquia e permite procurar componentes nos objetos acima.

Rust normalmente é compilado para código de máquina antes de executar. O objetivo do fluxo novo é compilar somente o módulo dos scripts quando o código mudar e manter a engine carregada. **Clicar em Play não deve executar Cargo nem recompilar o jogo.** O módulo pronto é reutilizado dentro do editor. O primeiro build e mudanças de dependências ainda podem levar tempo; isso deve aparecer como andamento em segundo plano, sem congelar a interface. Alterar uma textura ou cena não exige compilar Rust.

**Ray Tracing** calcula caminhos de luz e pode refletir objetos que estão fora da câmera. Ligar um botão e ver brilho não comprova isso. A comparação em `captures/reflections-v1` mostrou o capacete e um marcador atrás da câmera aparecendo no espelho com RT e desaparecendo quando removidos. ReSTIR reaproveita amostras de luz para reduzir ruído; a qualidade final ainda precisa de ajuste. O campo de treino já possui disparos, recarga e alvos; consulte [FPS.md](FPS.md) para os controles e os limites atuais.

**DLSS e FSR** reconstroem a imagem; geração de quadros cria imagens intermediárias para a apresentação e não acelera a física. Vulkan e DirectX são formas de conversar com a GPU. Uma RTX não garante que todos esses recursos estarão disponíveis: também dependem do driver, das bibliotecas e do caminho de renderização. O diagnóstico deve mostrar o que realmente foi utilizado, sem substituir silenciosamente DLSS por FSR.

Na RTX 4050 desta validação, o editor abriu em DirectX 12 com DLSS disponível.
O caminho atual de RT da engine funcionou em Vulkan e não foi exposto em DirectX.
Por isso, use Vulkan para avaliar RT nesta versão. Isso é uma limitação da
integração atual, não uma conclusão sobre a capacidade física da placa.
A escolha da API fica em Configurações → Vídeo e áudio e exige reinício.
Ao investigar problemas de inicialização, também é possível informar
`--backend vulkan` ou `--backend dx12` ao executar o editor.

As **alturas do terreno** guardam a elevação de cada ponto da grade. Muitos zeros significam terreno plano, não um erro. É possível omitir a lista quando todo o terreno for plano, desde que o carregador reconstrua exatamente essa grade. Da mesma forma, um componente ausente não precisa ser salvo como `null`. A economia deve preservar compatibilidade e legibilidade.

Consulte `STATUS.md` para distinguir recursos observados funcionando, alterações ainda sem validação e requisitos pendentes. As fotos de progresso ficam em `docs/captures`; uma imagem intermediária com defeitos não é apresentada como resultado final aprovado.

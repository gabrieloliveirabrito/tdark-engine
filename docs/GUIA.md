# Entendendo o TDark

## Terreno, vegetação e vento

A cena `Assets/Scenes/vegetation.json` do sandbox é independente do FPS. Selecione
Terrain e habilite o pincel para elevar, rebaixar, suavizar, nivelar, abrir/fechar
buracos, pintar solo ou vegetação. Um arraste cria uma operação de desfazer.
Em Vegetação, carregue o catálogo de espécies do projeto e ajuste densidade,
variações, porte, apoio, inclinação, altitude e permissão para cavernas.

As plantas são derivadas de máscaras e sementes. Elas não aparecem como milhares
de objetos na hierarquia. Pintar uma região não garante aceitar todos os tufos:
cada candidato precisa de suporte e espaço; a prévia informa rejeições. Uma
baixada aberta pode ser adequada. Um buraco estreito, uma borda sem apoio ou um
teto atravessando a copa devem impedir o plantio. Cavernas usam malhas e aberturas
reais; não há escultura volumétrica nesta etapa.

Para usar um modelo de caverna ou plataforma importado, selecione o objeto fixo
e escolha **Adicionar componente → Superfície de pintura e colisão da malha**.
Depois marque **Permitir plantio no piso** e **Interior / caverna** conforme o
objeto. A engine copia os triângulos para as consultas e a colisão, preservando
os materiais do modelo. Se modificar o modelo depois, use **Atualizar triângulos
do modelo**. Malhas com skin precisam de uma representação estática apropriada.

As camadas de solo são preparadas em segundo plano por setor. O bake padrão
tem 256 pixels por setor de até 8 m e pode ser ajustado até 1024; as texturas
originais ficam preservadas. Raster e RT usam os mesmos mapas derivados.
O painel informa quantos setores estão prontos e mostra falhas de carregamento.
Enquanto prepara um material, o setor continua visível com seu material anterior.

O painel de Environment inclui velocidade, rajadas, turbulência e semente do
vento. O código do jogo pode chamar `scene.environment.set_wind(configuracao)`
ou `scene.environment.transition_wind(configuracao, segundos)`. O relógio do vento
acompanha a simulação e pausa com o jogo, sem depender da duração do dia.
Durante Play, mudanças permanecem temporárias até usar Aplicar cena.
Environment também permite escolher uma exposição própria para a cena, sem
alterar a configuração de exposição de outros mapas do projeto.

**API do Game** escolhe Vulkan/DX12 para a imagem dentro da aba Game. Quando a API
difere da interface, um auxiliar sem janela entrega os quadros; scripts, áudio e
simulação continuam no editor. Preparar outra API pausa o jogo até receber a
imagem. A API efetiva aparece sobre o viewport; erros ficam visíveis nele.

Sem RT, SSR reflete conteúdo disponível na tela, planos podem refletir objetos
fora dela e probes capturam o ambiente local. SSR e probes são aproximações.
Os resultados e limites desta integração ficam em STATUS; a presença de um
controle ou de um shader não substitui validação nativa.

Shaders da GPU usam otimizações também no desenvolvimento. Para investigar
shaders com símbolos e sem otimizações, abra o editor com `--graphics-debug`
(ou `WGPU_DEBUG=1`). A validação da API gráfica permanece habilitada no build de
desenvolvimento; o modo de depuração dos shaders tem custo especialmente alto
em DX12.

O TDark tem duas partes: a ferramenta para criar jogos e o jogo que usa essa ferramenta. Uma mudança no perseguidor do sandbox deve ficar no jogo; não deve transformar o perseguidor em uma regra obrigatória para todos os jogos feitos com a engine.

O **editor** é a janela onde você monta a cena, seleciona objetos e altera propriedades. A aba **Scene** usa uma câmera livre para trabalhar. A aba **Game** usa a câmera do jogador. **Play** executa uma cópia temporária da cena; Parar descarta essa execução. Para guardar uma alteração feita durante o jogo, use Aplicar cena ou Aplicar seleção.

A janela do editor começa maximizada. O contador no canto inferior direito fica
visível na tela inicial, na edição e no Play, mesmo com Desempenho fechado.
Ele mede a frequência real do loop do editor numa janela recente de amostras;
não é uma contagem de quadros gerados nem um benchmark isolado do jogo.

Para colocar Hierarquia, Inspetor, Biblioteca, Console ou Assets abertos em outro
monitor, destaque a aba ou use o botão direito sobre ela e escolha **Abrir em
janela separada**. Na janela criada, **Encaixar no editor** devolve a aba. Fechar
essa janela também devolve o painel. Scene e Game continuam na janela principal.

O **core** é a caixa de ferramentas compartilhada: terreno, física, movimento, áudio, navegação e dados de cena. Ele não deve conter as regras de um FPS específico. A pasta `crates/desktop` contém a interface e a renderização. `crates/services` contém os serviços de rede. Em Rust, uma *crate* é uma biblioteca ou programa que pode ser compilado separadamente.

O **sandbox**, em `examples/tdark-sandbox`, é um projeto de jogo independente. Suas regras ficam em `src`. Por exemplo, `src/gameplay/monster.rs` define como o perseguidor decide um alvo. O editor deve mostrar esse tipo e permitir abrir sua definição. Isso facilita descobrir de onde uma propriedade ou comportamento veio.

**Assets** são os arquivos de conteúdo: modelos 3D, texturas, sons e cenas. As cenas ficam em `Assets/Scenes`. Uma cena guarda quais objetos existem, onde estão e quais componentes possuem. O código Rust e o manifesto `Cargo.toml` ficam fora de Assets porque são o código e a configuração de compilação do jogo.

A **Biblioteca** deve mostrar os arquivos de Assets, com navegação por pastas. Um modelo GLB costuma conter malhas, materiais e texturas no mesmo arquivo. Um glTF pode depender de imagens e arquivos `.bin` ao lado dele: mantenha esse conjunto junto. Arrastar um modelo para Scene cria uma instância dele; não altera o arquivo original. Criar cubos e outras primitivas fica no menu Criar.

Um **componente** é uma função ou propriedade que um objeto possui. Transform guarda posição, rotação e escala. Collider descreve a forma usada pela física. Living guarda vida e movimento. A classe do jogo combina esses componentes com suas próprias regras. O vínculo *parent* organiza objetos em uma hierarquia e permite procurar componentes nos objetos acima.

Os **limites do mundo** são configurados ao selecionar Terrain. X e Z mantêm
o corpo do personagem dentro da área; Y mínimo é o limite de queda. No FPS,
abaixo de −12 m, o jogador volta ao SpawnPoint e a queda é zerada. As bordas
visíveis continuam usando Collider. Essa proteção pertence à engine; decidir
quando o soldado persegue, atira e recarrega pertence à classe Soldier do jogo.

Rust normalmente é compilado para código de máquina antes de executar. O objetivo do fluxo novo é compilar somente o módulo dos scripts quando o código mudar e manter a engine carregada. **Clicar em Play não deve executar Cargo nem recompilar o jogo.** O módulo pronto é reutilizado dentro do editor. O primeiro build e mudanças de dependências ainda podem levar tempo; isso deve aparecer como andamento em segundo plano, sem congelar a interface. Alterar uma textura ou cena não exige compilar Rust.

**Ray Tracing** calcula caminhos de luz e pode refletir objetos que estão fora da câmera. Ligar um botão e ver brilho não comprova isso. A comparação em `captures/reflections-v1` mostrou o capacete e um marcador atrás da câmera aparecendo no espelho com RT e desaparecendo quando removidos. ReSTIR reaproveita amostras de luz para reduzir ruído; a qualidade final ainda precisa de ajuste. O campo de treino já possui disparos, recarga e alvos; consulte [FPS.md](FPS.md) para os controles e os limites atuais.

**DLSS e FSR** reconstroem a imagem; geração de quadros cria imagens intermediárias para a apresentação e não acelera a física. Vulkan e DirectX são formas de conversar com a GPU. Uma RTX não garante que todos esses recursos estarão disponíveis: também dependem do driver, das bibliotecas e do caminho de renderização. O diagnóstico deve mostrar o que realmente foi utilizado, sem substituir silenciosamente DLSS por FSR.

Na RTX 4050 desta validação, o editor abriu em DirectX 12 com DLSS disponível.
O caminho atual de RT da engine funcionou em Vulkan e não foi exposto em DirectX.
Por isso, use Vulkan para avaliar RT nesta versão. Isso é uma limitação da
integração atual, não uma conclusão sobre a capacidade física da placa.
O editor usa Vulkan por padrão no Windows e Linux, independentemente da API
salva para o jogo; no macOS usa Metal. **Jogar** continua dentro do editor e
usa a API escolhida em **API do Game → DirectX 12** ou **Vulkan**. Se ela for
diferente da API do editor, somente a renderização usa um processo auxiliar
sem janela. A imagem aparece na aba Game; scripts, física e áudio continuam no
editor. Não há Cargo ao jogar ou trocar essa API. **Voltar à API do editor**
encerra o auxiliar e preserva a sessão da simulação. Parar descarta as mudanças
temporárias, salvo aplicação explícita da cena. Logs ficam em `.tdark/previews/`.

O transporte atual faz leitura da GPU para memória compartilhada e nova carga
da imagem na GPU do editor. Esse caminho tem custo e atraso; não usa uma textura
compartilhada diretamente entre as duas APIs. Contadores de quadros recebidos
não representam FPS de apresentação. Frame Generation nesse transporte fica
desativado. Consulte STATUS para a evidência de RT e reconstrução em cada API.

A configuração de API em **Vídeo e áudio** continua disponível para o jogo.
Durante diagnóstico, `--backend vulkan` ou `--backend dx12` força explicitamente
a API do processo inteiro, inclusive do editor, e exige reabri-lo.

As **alturas do terreno** guardam a elevação de cada ponto da grade. Muitos zeros significam terreno plano, não um erro. É possível omitir a lista quando todo o terreno for plano, desde que o carregador reconstrua exatamente essa grade. Da mesma forma, um componente ausente não precisa ser salvo como `null`. A economia deve preservar compatibilidade e legibilidade.

Consulte `STATUS.md` para distinguir recursos observados funcionando, alterações ainda sem validação e requisitos pendentes. As fotos de progresso ficam em `docs/captures`; uma imagem intermediária com defeitos não é apresentada como resultado final aprovado.
## Preparação de destruição e renderizador nativo experimental

No Inspector, modelos importados agora têm a seção **Renderizador de modelo**.
Os controles de física mostram tipo do corpo, massa em kg, atrito, restituição
e amortecimento. Use **Dinâmico** para objetos móveis e **Fixo** para estruturas.
A força de empurrão dos personagens aparece em newtons.

Ative **Preparar destruição**, configure vida, tiros, impactos, partes e material
interno e pressione **Fraturar mesh** fora de Play. O processamento ocorre em
segundo plano e salva um prefab em `Assets/Prefabs/Fractured`, com peças filhas,
materiais e arquivos de geometria próprios. Arraste esse prefab para a cena.
O original permanece preservado. As peças ficam montadas no editor; a instância
só recebe corpos independentes ao esgotar a vida no runtime ou pelo comando
explícito `Scene::break_prefab`. Stop descarta o estado temporário do Play.
O estado intacto exibe a malha original, preservando também a transparência.
As peças são pré-carregadas e ocultas até a quebra. **Mostrar peças no Scene**
permite inspecioná-las sem ativar física; mover uma peça manualmente é uma edição
explícita que quebra aquela instância, com suporte ao histórico da cena.
O módulo de scripts usa ABI 4 para preservar os novos componentes; módulos
antigos precisam ser recompilados. Jogar continua sem chamar Cargo.

A preparação atual aceita primitivas volumétricas e modelos glTF/GLB estáticos
fechados, até 128 partes, preservando materiais e dois canais UV. Rigs exigem
exportação de uma pose estática; superfícies abertas precisam de espessura.
Os cortes são planos com tampas internas e suportam contornos com furos; não
há fratura procedural por bala nem propagação estrutural. Cada peça usa colisor
convexo preparado offline, que aproxima concavidades. Modelos importados sem
colisão autoral recebem também um colisor convexo intacto. O dano de impacto
estima a energia linear de aproximação em contatos novos. Contato de personagens fica
excluído por padrão. Dano de tiro pode ser enviado com
`scene.damage(id, DamageSource::Bullet(valor))`.

Falhas confirmadas de dados de modelos aparecem em vermelho no Scene e no
Inspector, com o motivo. A verificação é assíncrona e acompanha alterações na
origem e dependências externas; **Revalidar modelo** permite repetir manualmente.
Esse aviso não faz parte da cena serializada, do Game ou do jogo exportado.

Os crates `tdark-renderer` e `tdark-rhi` iniciam a migração nativa. O caminho
experimental implementa upload/readback, raster offscreen, profundidade,
base color, roughness/metallic, luz direcional, exposição e tone mapping, sem
Bevy. Ele ainda não substitui o host editorial/runtime: modelos importados,
animação, texturas, terreno com materiais, vegetação, sombras, reflexos, RT/PT,
denoising, upscalers, áudio/input e apresentação precisam de migração/paridade.
DX12 e Metal nativos permanecem pendentes. Conteúdo ainda não suportado retorna
erro; não é omitido silenciosamente.

Para validar esse estágio em Windows x64 com Vulkan, sem salvar imagens:

```powershell
python scripts/setup_native_renderer.py
cargo test -p tdark-rhi --test vulkan_transfer --locked -- --ignored --nocapture
cargo test -p tdark-renderer --features vulkan-raster --test native_pbr --locked -- --include-ignored --nocapture
```

O setup armazena somente em `target/native-tools` a distribuição oficial do
[DXC](https://github.com/microsoft/DirectXShaderCompiler/releases/tag/v1.10.2611),
fixada por versão e SHA-256. Outros hosts podem fornecer o DXC com suporte a
SPIR-V por `DXC_PATH`; o compilador não é dependência do jogo exportado.

## MCP local e apresentação nativa

O editor e o runtime podem expor consultas locais com `--mcp`. Isso é opt-in:
não abre porta na rede nem captura a tela. O próprio processo do editor mantém o
servidor e usa o transporte [stdio do MCP](https://modelcontextprotocol.io/specification/2025-11-25/basic/transports)
por `--mcp-stdio`; o descritor temporário fica em
`.tdark/mcp/<pid>.json`; não compartilhe esse arquivo. Fechar a sessão remove-o.

```powershell
cargo build -p tdark-desktop --bin tdark-editor --locked
.\target\debug\tdark-editor.exe --project examples/tdark-sandbox --mcp
```

No cliente MCP, configure o próprio executável `target/debug/tdark-editor.exe`
com `--project <caminho absoluto do projeto> --mcp --mcp-stdio`. O processo
permanece como editor gráfico e o protocolo usa somente stdin/stdout; a
integração não registra automaticamente o servidor em clientes externos.

As ferramentas são `engine_status`, `scene_entities`, `scene_entity` e
`console_tail`. A hierarquia retorna até 100 itens por consulta, 40 por padrão;
use `offset` e `limit`. Geometria e texturas não são incluídas. Consultas não
acionam compilação, captura, atualização dos assets ou salvamento da cena.
As respostas têm limite de tamanho e erros reais; não garantem economia fixa
de tokens, mas permitem consultar somente o estado necessário.

No editor, `--mcp --mcp-write` habilita também `play_control` e `scene_transform`.
Transforms usam posição/escala em metros e rotação em graus; a edição participa
do histórico autoral e não salva arquivos. Play mantém o estado temporário.
Runtime e host nativo oferecem somente leitura. O protocolo não executa código
arbitrário. Para verificar uma sessão sem imagens nem edições:

```powershell
python scripts/mcp_smoke.py --project examples/tdark-sandbox
```

`tdark-native` é o primeiro host do editor nativo, dentro de
`crates/desktop/native`, sem Bevy ou wgpu. Ele apresenta o raster Vulkan/Ash em
uma janela Win32 com viewport, hierarquia, inspector e console/status nativos,
além de controles de câmera por setas/roda do mouse. Os painéis são somente
leitura neste marco. Sem `--scene`, abre uma cena de validação identificada como
tal; `--scene <json>` carrega somente conteúdo já suportado pelo renderer nativo
e rejeita os demais recursos.

```powershell
cargo build -p tdark-native --locked
.\target\debug\tdark-native.exe --project examples/tdark-sandbox --mcp
```

Geometria e pipeline são preparados na abertura; mover a câmera não os recria.
Resize recria a swapchain e o alvo; minimizar suspende o desenho. A transferência
para a swapchain ocorre na GPU, sem readback da imagem. O caminho ainda usa
sincronização de um quadro por vez. Este marco de apresentação não substitui o
editor completo: Inspector, docking, modelos importados, animação, materiais
texturizados e demais recursos listados acima continuam em migração. O editor
habitual permanece Bevy até haver paridade funcional.

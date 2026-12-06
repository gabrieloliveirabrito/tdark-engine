# Cobertura do plano

## Host nativo do editor e histórico RT — 6 de dezembro de 2026

- O `tdark-native` agora abre um shell de editor Win32 sem Bevy: viewport Vulkan/Ash,
  hierarquia, inspector e console/status nativos. Os painéis são somente leitura
  neste marco; edição autoral, docking completo, assets e animação continuam
  pendentes. A execução local de 5 s apresentou 694 quadros na RTX 4050, sem
  recriação inesperada além da criação inicial do swapchain.
- O histórico temporal do RT deixou de ser invalidado por movimento comum da
  câmera. Solari usa vetores de movimento e reprojeção durante órbita/pan; o
  reset fica restrito a resize e mudança de configuração. Dois testes cobrem
  movimento normal e reset por viewport/configuração.
- `AGENTS.md` e `SPECS/` não apresentam alteração local nesta branch; a revisão
  observada segue no commit `fefd187`. As modificações pendentes em `.cursor/rules`
  foram preservadas fora do lote.
- Limitação: não foi feita captura visual. O host nativo foi validado por build,
  execução e relatório; a ausência de chiado precisa de validação visual/manual
  com RT ativo e arraste real da câmera.

## MCP integrado, fronteira engine/editor e diagnóstico RT/PT — 5 de dezembro de 2026

- `AGENTS.md` não tem alteração local (`git diff -- AGENTS.md` vazio). A revisão
  de instruções presente no HEAD é `fefd187`; as alterações em `.cursor/rules`
  permanecem separadas e não foram incluídas neste lote.
- O MCP agora é hospedado pelo próprio editor: `tdark-editor.exe --project
  <projeto> --mcp --mcp-stdio`. O binário separado foi removido. A superfície é
  limitada, com leitura por padrão e mutações somente com `--mcp-write`.
  `scripts/mcp_smoke.py` validou initialize, ferramentas, paginação e rejeição
  de argumentos inválidos contra um processo real do editor.
- `tdark-engine` separa contratos, renderer, RHI e automação do frontend. O host
  nativo compila sem Bevy/wgpu e os testes Vulkan/PBR anteriores continuam
  válidos. O editor legado ainda usa Bevy; Inspector, docking, assets,
  animação, áudio/input e a apresentação completa ainda precisam migrar antes
  de remover esse frontend com segurança.
- A navegação deixou de rebakear por morte/desativação temporária de agente:
  clearance é autoria estática. O teste de geometria (8) e o ciclo do soldado
  (2) passaram.
- RT medido com Realtime/DLSS terminou sem alteração de configuração, câmera
  ativa e sem erros de pipeline; houve passe Solari e 4 amostras por quadro,
  mas nenhum passe de DLSS Ray Reconstruction foi observado. PT/Reference
  também terminou sem erro de pipeline e com 4 amostras por quadro; a telemetria
  não expôs passe `pathtracer`, portanto sua qualidade ainda não está comprovada.
  O status agora distingue explicitamente “PT ativo; reconstrução temporal não
  aplicada” e “ReSTIR ativo; DLSS Ray Reconstruction não observado”.
- Pendentes: executar a apresentação nativa completa do editor (UI/Inspector),
  provar o caminho PT no backend e integrar reconstrução/denoising reais antes
  de declarar paridade com RT/PT de produção.

## Destruição preparada e início do renderer nativo — 5 de dezembro de 2026

- O trabalho anterior foi preservado no [PR #1](https://github.com/gabrieloliveirabrito/tdark-engine/pull/1),
  sem merge. A branch órfã `claude` foi publicada com somente `.gitignore`,
  `.gitattributes` e `CLAUDE.md`, no worktree `../tdark-engine-claude`.
  Este lote está na branch `feature/native-renderer`, sem novo PR.
- `Fraturar mesh` prepara cortes fechados offline e publica um prefab com peças
  filhas, materiais e colisores convexos, preservando o asset original. O prefab
  exibe o original intacto; peças ficam pré-carregadas e ocultas. A prévia no
  Scene não ativa física. Mover peças explicitamente quebra aquela instância.
  Tiros/impactos só ativam as peças durante a simulação. Massa, atrito,
  amortecimento, restituição, empurrão, vida e resistência são configuráveis;
  contato do personagem não danifica pilares por padrão. Scripts usam ABI 4.
- Modelos importados agora têm seção de renderizador no Inspector. Defeitos
  confirmados nos dados geram aviso e contorno vermelho somente no editor,
  com revalidação assíncrona. TacticalSoldier passou na validação dos dados;
  lentidão não é tratada como prova de asset defeituoso.
- Corrigida uma causa de reconstrução da navegação: o ruído numérico na escala
  de um personagem girando não deve alterar configurações estáticas. A regressão
  reproduziu o defeito a 1 grau antes da correção. Ainda existem picos de
  reconstrução em jogo; o desempenho do soldado não está totalmente resolvido.
- Corrigida a janela preta da prévia standalone: ela executava a troca de API
  do editor e podia desativar sua câmera 3D. Um teste cobre esse isolamento;
  o diagnóstico agora rejeita câmera inativa. O usuário confirmou cenário e
  modelos visíveis na nova execução, com passes 3D e pipelines sem erros.
  As medições anteriores da janela preta não validam desempenho de renderização.
- A execução raster Vulkan final durou 30 s na RTX 4050 Laptop, sem alterar
  configurações salvas: 26 amostras, mediana de intervalo de quadro de 10,71 ms,
  máximo amostrado de 291,30 ms e pico de navegação de 427,84 ms; a revisão da
  navegação variou de 1 a 5. São amostras locais, não garantia de FPS ou paridade.
- `renderer` e `rhi` implementam Vulkan nativo independente de Bevy: memória,
  buffers, transferências sincronizadas, raster offscreen com profundidade,
  PBR básico, luz e tone mapping. DXC fica no cache local, fixado por hash.
  Conteúdo sem suporte retorna erro. O editor/runtime principal continua Bevy.
- Validação Windows: testes direcionados de core (37), desktop (7, mais a
  regressão da câmera), ciclo do soldado (2), transferências Vulkan (1) e PBR
  nativo (2) passaram. Editor e módulo de scripts compilados; clippy dos novos
  crates com `--no-deps` passou. Sincronização documental e whitespace verificados.
  Nenhuma captura nova ou compilação para plataformas adicionais foi realizada.
- Pendentes: eliminar os demais picos de navegação, validar manualmente todo o
  fluxo de fratura/undo no Inspector, migrar apresentação, assets, animação,
  áudio/input e editor para o backend nativo, implementar paridade de sombras,
  reflexos, RT/PT, denoising e upscalers. DX12/Metal nativos e o nível das
  referências Control/FC5/CryEngine permanecem marcos futuros.

## Sincronização das instruções e plataformas no CI — 5 de dezembro de 2026

- Adicionada a exigência de pedido explícito da plataforma para WASM/web,
  mobile e outros alvos adicionais nas entradas compartilhadas e na SPEC 012.
  O CI deixou de instalar e verificar WASM automaticamente.
- Corrigidos os hashes das regras `.md`/`.mdc`: LF e CRLF agora produzem a mesma
  revisão, evitando divergência após o checkout do Git. As três entradas,
  `.gitignore` e `.cursor/sync-state.json` foram regenerados pelo sincronizador.
- Os testes do sincronizador passaram a copiar as regras numeradas e editar
  o corpo autoral. Incluídas regressões para LF/CRLF, mudanças de conteúdo e
  preservação dos bytes dos arquivos binários adicionais.
- Validações executadas: `python scripts/sync_instructions.py --check` e
  verificação do diff sem erros de whitespace. Testes Python, Cargo e builds
  não foram executados localmente; o resultado do CI após o envio ao PR está
  pendente.

## Terreno, vegetação e Game embutida — 4 de dezembro de 2026

Esta seção substitui os limites da antiga **Prévia em janela** descrita abaixo.
O FPS existente e suas alterações anteriores foram preservados. O novo exemplo
é `examples/tdark-sandbox/Assets/Scenes/vegetation.json`, de 128 × 128 m.

- As 15 variantes do pacote fornecido foram convertidas com geometria preservada,
  pivô na base, PBR, recorte alfa, AO e pesos de vento. Catálogo, origem, hashes e
  crédito CC BY 4.0 de LOLIPOP acompanham os arquivos. Os três solos usam fontes
  Poly Haven 2K, CC0, com hashes e atribuição registrados no projeto.
- O terreno tem pincéis de elevar/rebaixar, suavizar/nivelar, abrir/restaurar
  aberturas e pintar até quatro camadas PBR. Materiais são preparados em segundo
  plano por setor de até 8 m; o bake padrão é 256 px, ajustável até 1024 px.
- Vegetação é uma receita determinística com densidade, espécies e sementes,
  derivada em setores, sem um objeto persistente por tufo. Pintar, apagar,
  preencher, desfazer e refazer usam o histórico da cena. Revalidação depende
  da geometria e dos materiais locais, incluindo transformações da superfície.
- Apoio, proximidade de aberturas, declive, altitude, cobertura interior e espaço
  livre para a planta são verificados. Pintura verifica visibilidade do piso a
  partir da câmera. A superfície e a altura de referência impedem reprojeção em
  outro andar. Baixadas abertas não são proibidas apenas por sua elevação.
- Aberturas removem os triângulos de renderização, colisão e navegação do terreno.
  Cavernas usam malhas estáticas com colisão triangular. Não há editor volumétrico
  nem navmesh sobre o piso das cavernas; a navegação atual continua no heightfield.
- Vento tem configuração serializada, alteração e transição pela API pública.
  Seu tempo segue a simulação e congela na pausa. Raster, profundidade/sombras,
  vetores de movimento e geometria de RT recebem a deformação. Bounds raster
  incluem a excursão do vento; folhas usam teste alfa nos raios e redução gradual
  por distância. Transições não invalidam todos os materiais a cada quadro.
- SSR usa renderização deferred; planos usam câmera refletida com recorte e
  projeção; probes locais capturam uma face por quadro e publicam o cubo completo.
  Capturas HDR aplicam exposição no consumidor. Há controles de resolução e
  ativação das técnicas. A cena pode definir exposição sem alterar outros mapas.
- **API do Game** mantém o editor em Vulkan e pode enviar a renderização a um
  auxiliar DX12 offscreen. Simulação, scripts e áudio continuam únicos no editor.
  Quadros usam memória compartilhada com confirmação de liberação, numeração e
  rejeição de dimensões antigas após resize. A mira usa a câmera do quadro
  recebido. O auxiliar é encerrado ao parar ou voltar à API do editor.
- O protocolo do módulo Rust passou à ABI 3: snapshots transportam alterações
  da cena, evitando serializar terreno e todas as máscaras a cada quadro.
  Código alterado recompila em segundo plano; Jogar não chama Cargo.

**Limites técnicos:** SSR depende do conteúdo em tela. Probes têm paralaxe e
latência de atualização, e suas seis faces podem representar instantes diferentes.
O orçamento atual atualiza um plano e uma face de probe por quadro. Bounds de
obstáculos primitivos para plantio são conservadores; malhas SurfaceMesh usam
triângulos. O transporte DX12 faz readback e upload, com custo e atraso adicionais;
Frame Generation fica desativado nele. FPS de apresentação e VRAM não são
inferidos de contadores de quadros recebidos. Mipmaps/compressão por alvo e
validação em outras GPUs/SOs continuam pendentes.

Os testes de regressão novos cobrem baixadas/buracos, cavernas/altura, pisos
sobrepostos, repetibilidade/revalidação, pausa/transição do vento e snapshots
incrementais. Foram compilados, sem executar testes Rust, conforme as instruções.
A evidência nativa e as medições finais serão registradas nesta seção.

## FPS permanente, janelas nativas e prévia por API — 4 de dezembro de 2026

Registro histórico do lote anterior: a prévia externa foi substituída pelo
transporte para Game descrito acima. As demais evidências deste lote permanecem.

O editor inicia maximizado e mostra FPS no canto inferior direito, inclusive
no seletor de projetos, na edição e no Play. A média usa os intervalos do
relógio real, sem o limite de delta da simulação; não representa FPS gerado.
Hierarquia, Inspetor, Biblioteca, Console e Assets abertos podem ser enviados
para janelas nativas pelo menu da aba. Encaixar ou fechar a janela devolve a
aba à área principal. A atualização gráfica agora identifica explicitamente
a janela primária, mantendo diagnóstico e configuração com vários painéis.

O editor usa Vulkan por padrão no Windows/Linux e Metal no macOS. A API salva
do jogo não muda sua interface. **Prévia em janela** cria um processo com
renderer independente e permite experimentar DX12 sem reiniciar o editor.
O processo recebe snapshots atômicos da cena e das configurações e carrega uma
cópia do módulo já pronto; abrir a prévia não compila scripts. Fechar o editor
também encerra a prévia que ele abriu. O Play existente continua embutido.

A execução nativa comprovou inicialização maximizada, contador sem Desempenho
aberto, Play com FPS, Inspetor destacado e encaixado, Console destacado e
devolvido ao fechar sua janela, além de jogo DX12 com arma/cenário/HUD enquanto
o editor manteve Vulkan. DX12 detectou DLSS e FSR na RTX 4050; o relatório
registrou solicitação DLSS Balanced e contadores de geração de quadros. Isso
não comprova a qualidade de todos os modos de reconstrução/FG. A dependência
ainda não fornece `BUFFER_BINDING_ARRAY` em DX12, bloqueando Solari RT e Path
Tracing. A sessão simultânea também apresentou lentidão e timeouts de
swapchain no editor sob carga; o perfil mostrou custo elevado das sombras
raster Ultra. Não há comparação controlada de desempenho nem paridade DX12.

**Limites:** a prévia é uma janela própria, ainda sem um renderer DX12 dentro
da aba Game. Scene/Game e os diálogos auxiliares permanecem na janela principal.
Arraste de assets entre contextos de janelas diferentes e outros sistemas
operacionais não foram validados. Evidências em `captures/editor-windows-v1`.
Compilações desktop agrupadas, formatação, sincronização e diff foram
verificados; nenhum teste Rust ou clippy foi executado neste trabalho.

## FPS armado e recuperação de queda — 4 de dezembro de 2026

A arena passou de 32 × 32 para 96 × 96 m, com muros de quatro metros,
coberturas e luminárias adicionais. `WorldBounds` é um contrato opcional da
cena, editável ao selecionar Terrain e transportado pelas edições do Play.
X/Z consideram o corpo inteiro; no FPS, o limite fica dentro dos muros.
Abaixo de Y = −12 m, o jogador retorna ao SpawnPoint e sua queda é zerada;
sem SpawnPoint, ou para NPCs, usa a posição inicial. A recuperação não emite
passos pela distância teleportada nem interpola o personagem através do vazio.
Cenas antigas sem o campo preservam seu comportamento. A névoa acompanha
terrenos maiores para não esconder o mapa ampliado.

O M4 com braços e animações de BarcodeGames foi convertido do FBX fornecido
pelo usuário. A recarga usa os clipes reais: cerca de 3,63 s ou 3,8 s vazia.
O Modern Tactical Soldier de ItsKrish7 é originalmente estático; recebeu
esqueleto ajustado, transferência de pesos e movimentos de rifle do humanoide
existente. A geometria e as texturas foram preservadas sem decimação. Créditos
CC BY 4.0, adaptações e hashes acompanham os modelos e `ASSET-CREDITS.md`.
O M4A1 CC0 anterior continua conectado ao socket da arma de mundo.

A classe Soldier fica no projeto independente: detecção e memória da última
posição visível, perseguição pela navmesh, tiro bloqueado por colliders,
dano, recarga e reaparecimento. O HUD mostra vida; a morte interrompe movimento
e tiro até o retorno do jogador. A engine ganhou reprodução única e reinício
de clipes, e a troca de animação não recria a malha.

Compilações agrupadas do editor e da biblioteca do jogo passaram. Formatação
dos dois manifestos, sintaxe dos scripts Python, `git diff --check` e
sincronização de instruções passaram. Não foram executados testes Rust,
Clippy, build release ou nova validação Wasm. A série nativa
`captures/fps-combat-v3` comprovou perseguição de aproximadamente 14,1 m,
dano de 100 para 90 e 40, recarga, três acertos para derrotar o inimigo,
reaparecimento, retorno de Y = −30 ao spawn e contenção de uma edição para
X = 60 em aproximadamente X = 45,17. Terminou com código zero e sem erros de
pipeline. A revisão aproximada revelou a inclinação do rifle no socket, que
foi calibrado depois; o disparo visual parte de um ponto de cano aproximado.

A tentativa Vulkan seguinte, `captures/fps-combat-v4`, foi interrompida por
timeouts da swapchain/janela com outras sessões do editor/runtime abertas.
Apenas essa sessão de captura foi encerrada. As alterações concorrentes de
janelas/prévia foram preservadas. A série final `captures/fps-combat-v5`, em
DirectX 12/raster, concluiu com código zero e zero erros de pipeline após a
calibração do socket. Repetiu o fluxo completo: cerca de 14,7 m de perseguição,
vida de 100 para 90 e 40, três acertos, recargas, reaparecimento, recuperação
ao SpawnPoint e contenção em X aproximadamente 45,17. As advertências de RT
indisponível em DX12 são esperadas; esse protocolo usou raster e não valida RT.
As oito capturas reais e o relatório acompanham a descrição do procedimento.
O ambiente de treino, mãos e equipamento do
rig adaptado ainda precisam de acabamento artístico; a arena ampliada não
recebeu revisão noturna ou avaliação auditiva, e sons de tiro não foram
acrescentados. As capturas não são benchmark de desempenho.

## Seleção, biblioteca e Path Tracing — 4 de dezembro de 2026

A seleção ganhou uma câmera de composição independente da iluminação, com
aramado da geometria selecionada e dos seus filhos. Os indicadores não entram
nas estruturas de raios nem dependem do resultado do Path Tracing. A Biblioteca
usa cartões em grid e identifica prefabs pelo nome da raiz e pela quantidade de
objetos, mantendo os nomes dos arquivos no tooltip. Modelos e prefabs recebem
miniaturas rasterizadas na CPU por uma fila em segundo plano, sem reduzir a
geometria dos arquivos de origem. A prévia é estática, com iluminação simplificada;
não reproduz animações, efeitos RT ou todos os detalhes de materiais do viewport.
Recentes ganhou remoção individual do
atalho, indicação de projeto inexistente e rolagem; não remove pastas do disco.

O Path Tracing de referência passou a quatro caminhos por pixel por quadro e
ganhou filtragem espacial opcional de exibição. Normal, distância, albedo e
luminância guiam o filtro; espelhos propagam os guias até o objeto refletido.
A acumulação de radiância permanece sem filtragem. A comparação nativa em
`captures/path-denoise-v2` inclui imagens com e sem filtro, câmera fixa,
controle negativo e zero erros de pipeline. O filtro diminui ruído, com custo
de GPU e possível suavização residual; movimento não permite a mesma convergência
da cena pausada. A primeira tentativa suavizava excessivamente o personagem e
foi substituída pelo filtro que considera o material refletido.

No DirectX 12, a distribuição passa a localizar DXC junto do executável. O
preparador `scripts/setup_dxc.py` baixa o release Microsoft fixado, verifica
SHA256 e preserva licenças. O teste com DXC removeu a falta de
`EXPERIMENTAL_RAY_QUERY`, mas o wgpu DX12 usado ainda não fornece
`BUFFER_BINDING_ARRAY`, exigido por Solari. **RT e Path Tracing em DX12 continuam
indisponíveis**; não foram simulados ou substituídos silenciosamente por Vulkan.
DLSS e FSR foram detectados no teste DX12 da RTX 4050. DLSS é uma capacidade
separada de RT; detecção não comprova todos os seus modos. Uma solicitação de
Path Tracing indisponível também não deve mais bloquear a reconstrução raster.

Foram feitas compilações nativas agrupadas para execução, sem novos testes Rust.
O protocolo `captures/editor-review-v2` terminou com código zero e comprovou
aramado em RT/Path Tracing, miniatura de prefab e ausência de erros de pipeline.
`captures/dx12-launcher-v2` registra a tela de recentes e as capacidades DX12.
O botão de remoção foi revisado no código e observado na janela; não foi usado
para apagar entradas reais do histórico do usuário durante a validação.

## Revisão atual na branch codex

As branches locais `development` e `codex` partem do snapshot `bf28fc2`; `codex`
fica ativa para esta implementação. Nenhum PR, remoto ou merge foi criado.

O lote atual inclui título com API efetiva, hierarquia em árvore com seleção
alinhada, Biblioteca com linhas de arquivos e pastas, controles dedicados de
LightingSource e abertura automática do console quando o build Rust falha.
Abrir outro projeto encerra a janela anterior após iniciar o novo projeto.
Um caminho relativo de projeto agora é normalizado antes de compilar scripts.

O disparo passou a receber o raio do centro da câmera renderizada. O M4A1 CC0
substitui o rifle de ferrolho na cena inicial, com carregador de trinta e modo
semiautomático. O humanoide MakeHuman detalhado está como candidato em Assets,
com clipes de rifle; segurar a arma e a validação nativa ainda estão pendentes.
As imagens de avaliação em `captures/asset-review-v1` foram feitas no Blender.

DLSS Ray Reconstruction foi integrado como feature opcional `dlss-rr`, com
timestamps reais dos passes no painel de desempenho. O build Windows concluiu;
o protocolo comparativo `captures/reflections-rr-v4` concluiu com código zero,
reflexos e redução de ruído observados e passe RR medido na GPU. Veja `DLSS-RR.md`. Foram encontrados
e corrigidos a inicialização num alvo de 1×1 pixel e o uso simultâneo de dois
controladores NGX; execução e finalização passaram na nova série. Movimento,
materiais adicionais e a cena FPS ainda precisam de revisão.
O FPS foi observado com M4A1, dois acertos centrais em ciclos independentes,
diagnóstico RR/GPU e relógio parado após encerrar Play. A noite ainda exige
ajuste: o céu fica claro e a iluminação do campo é fraca. Solari atualmente
registra luzes direcionais e malhas emissivas, sem integrar PointLight ao seu
caminho de amostragem; a fonte pontual raster não comprova luz pontual em RT.
Fotos e limites em `captures/fps-rr-v3/README.md`.

Não foram executados testes Rust neste lote. Português/inglês, prefabs por
arraste, refinamento completo da Biblioteca e aceite dos demais itens continuam
abertos. Os registros abaixo descrevem lotes anteriores.

## Fluxo atual: Assets e Play dentro do editor

O pedido curto está em `PEDIDO.md`; a explicação para quem não conhece Rust está
em `GUIA.md`, e os acessos tipados a componentes e classes em `API-DO-JOGO.md`.
O projeto independente está em `examples/tdark-sandbox`, com conteúdo em `Assets`
e cenas em `Assets/Scenes`. O inspetor apresenta Transform antes da classe.

Play passou a executar no editor, carregando um módulo de scripts independente
da renderização. Dois ciclos de Jogar/Parar foram observados sem modificar o
log de build nem a DLL. O primeiro build do módulo levou 58,28 segundos e não
compilou Bevy/renderer. A Biblioteca navega pelos arquivos reais; o arraste
GLTF foi corrigido e observado criando e selecionando o objeto na cena.
Captura e detalhes em `captures/assets-play-v1/README.md`.

Salvar a cena pelo editor reduziu o JSON de 37.108 para 20.524 bytes, preservando
os dados: componentes ausentes e alturas de um terreno inteiramente plano são
omitidos. O carregador reconstrói a grade. DirectX 12 foi executado no Windows,
com DLSS detectado. A revisão dinâmica da porta e os demais itens de aceite
continuam pendentes. As notas abaixo registram lotes anteriores;
as descrições de Play em processo separado não representam o fluxo atual.

Após a correção, o arraste GLTF foi observado criando e selecionando o objeto na
posição escolhida. DirectX 12 também foi identificado como backend efetivo na
RTX 4050, com DLSS disponível e sem erro de pipeline no relatório coletado.
FSR e RT não foram expostos nesse caminho; Vulkan segue necessário para o RT
atual. Fotos, relatório e limites estão em `captures/backend-dx12-v2/README.md`.

## FPS e reflexos: evidência atual

A cena inicial agora é `Assets/Scenes/fps.json`: rifle original Poly Haven com
mapas PBR 2K, recarga, dano por raycast, alvos reaparecendo e HUD real. O código
fica no sandbox e usa acesso a componentes pais e chamadas tipadas de métodos.
Os controles e as limitações estão em `FPS.md`. A sessão interativa registrou
alterações de munição e acertos; não substitui um ensaio controlado completo.
A arena ainda é simples, sem braços, ferrolho animado ou áudio de disparo.

As quatro imagens de `captures/reflections-v1` foram inspecionadas: o capacete
e o marcador atrás da câmera aparecem no reflexo com RT e desaparecem quando
removidos no controle negativo. Isso comprova reflexos fora da câmera em
Vulkan/Windows na RTX 4050. O relatório não registrou erros de pipeline. Há
ruído forte no path tracer; SR e FG estavam desligados para isolar o ensaio.

O lote seguinte evita marcar transforms idênticos como alterados, para não
reiniciar a acumulação do path tracer a cada quadro. Inclui exposição adaptativa
opcional e três luminárias, pois a primeira noite do FPS ficou escura demais.
Build nativo do workspace aprovado. A comparação `captures/reflections-v2`
confirmou a melhora da acumulação com câmera parada e repetiu o controle negativo
sem erros de pipeline. O modo Realtime continua ruidoso. A noite ainda precisa
de revisão visual.
Nenhuma suíte de testes Rust foi executada neste lote.

## Pacote em andamento: Bevy 0.20 e projetos independentes

O exemplo está em `examples/tdark-sandbox`, fora dos membros do workspace, com código próprio de Monster/Ally/Door. O editor ganhou tela inicial de projetos, seleção corrigida na hierarquia, acesso ao tipo e ao fonte Rust no inspetor, abas Scene/Game e compilação assíncrona disparada por mudanças nos scripts. O viewport usa uma textura própria para permitir reconstrução temporal no painel. As regras agora restringem testes a pedidos explícitos do usuário.

DLSS, FSR e Ray Tracing são detectados na RTX 4050 via Vulkan. Isso comprova detecção, não a correção visual de todos os modos: a integração gráfica está sendo depurada. As capturas e os resultados listados abaixo pertencem ao lote anterior; o Release distribuído ainda não representa este pacote. A porta recebeu ajustes de contato da junta e folga, com validação dinâmica ainda pendente. Não foram executados novos testes neste pacote.

Na continuação, Ray Tracing Realtime renderizou objetos no viewport e o modelo PBR Flight Helmet, mantendo a geometria e as texturas originais CC0 do Khronos. O build independente do sandbox concluiu e seu Play abriu com câmera Game; Scene restaurou a câmera de desenvolvimento durante a execução. As capturas `graphics20/02` a `04` documentam essas observações. Ruído e áreas escuras motivaram controles de qualidade/ReSTIR e iluminação de ambiente em implementação. Frame Generation e FSR ainda não têm validação visual suficiente; os números do lote antigo não comprovam esses caminhos.

Estado desta implementação: **base funcional executável; o aceite integral da primeira versão ainda está pendente**. O plano original não foi reduzido nem marcado como concluído.

A [auditoria de aceite](ACCEPTANCE.md) mantém todos os grupos do anexo e identifica a evidência ainda necessária para cada um.

## Implementado

| Área | Entrega concreta | Evidência / limite |
| --- | --- | --- |
| Repositório | Workspace Rust, Cargo.lock, MIT OU Apache-2.0, ignore para caches/builds, hooks e CI | Não há remoto ou PR criado |
| Instruções | AGENTS, CLAUDE e Cursor com corpos iguais, revisão compartilhada com `.gitignore` e `.cursor`, detecção de conflitos, watcher | Teste isolado exercita edição por qualquer origem, ignore, regra extra e conflito |
| Editor | Menus em português, seleção de projeto, hierarquia, inspetor, biblioteca, console, abas encaixáveis/destacáveis | Editor nativo Windows executado em Vulkan; CI dos outros SOs ainda não executado |
| Cena nova | Terreno plano 32 × 32 m, quadriculado 1 × 1 m, colisão, spawn, céu e sol, jogador Living de fallback | Testes para prefab válido, vazio e inexistente |
| Identidade | IDs persistentes, validação de terreno, transform, pais e ciclos | Alocador avança após carregar cenas |
| Medidas | Posição local/mundial, malha e colisor em metros, altura sobre terreno, proporção, snap e assentamento | Analíticos usam envelopes conservadores em escalas não uniformes |
| Edição 3D | Órbita, zoom, foco, seleção por raycast, eixos de translação arrastáveis | Validação manual completa dos gizmos ainda pendente |
| Terreno | Pincel com raio/força, elevar/rebaixar, bake compartilhado em blocos de 8 × 8 células | Malha, colisão e navegação reutilizam blocos intactos; teste das bordas compartilhadas |
| Primitivas | Cubo, plano, esfera, cilindro, cápsula e cone, índices, normais, UV, tangentes e tesselação | Caches por variante; testes de compartilhamento e integridade |
| Dia/noite | HH:MM, slider, presets, ciclo automático, pausa e API comum | Teste de meia-noite e iluminação; mesma implementação no runtime |
| Play | Simulação dentro do editor usando o módulo independente do jogo; jogar/pausar/parar e interpolação | Dois ciclos sem novo build observados; testes antigos do processo filho não validam o fluxo novo |
| Aplicar Play | Propriedades por ID, seleção/cena, gravação atômica, desfazer | Teste confirma que a cena permanece intacta antes da aplicação |
| Física | Rapier 60 Hz, interpolação, atrito, restituição, CCD, gravidade, contatos, juntas, forças e impulsos | Edições preservam corpos e velocidades não afetados; consultas não consomem alterações da simulação |
| Personagem | Cápsula cinemática, rampas, autostep, snap ao solo, salto e empurrão | Movimento testado em terreno plano; curso completo de rampas/degraus ainda pendente |
| Câmera | Primeira/terceira/alternável, terceira como padrão, perspectiva inicial, varredura contra obstáculos e listener ativo | WASD ou outro grupo de quatro letras; ações individuais por letras, Space, Enter ou setas |
| Consultas | Raycast primeiro/todos ordenados, sobreposição, sweep de esfera/cápsula e projeção | Filtros por camada, entidade ignorada e sensores; overlap retorna IDs, outras consultas incluem detalhes por colisor |
| Navegação | Navmesh triangular recortada por obstáculos, folga do agente, portais, A*, rotas contínuas e desvio local | Bake geométrico por blocos; testa corredores estreitos, declives, obstáculos móveis e destinos inacessíveis |
| Demonstração | Seis primitivas, caixa dinâmica, porta com junta, aliado e inimigo | Cena persistida em examples/tdark-sandbox |
| Componentes | SceneType, composição, registro de classes pelo módulo, campos no inspetor, acesso ao parent e métodos tipados | Rifle/Target exercitam a API no sandbox; migração de estado privado no hot reload pendente |
| Iluminação | PBR/HDR, sol, ambiente, sombras raster, Solari RT e path tracing; integração DLSS/FSR/FG | Reflexos fora da câmera comprovados em Vulkan; execução e qualidade de todos os modos SR/FG ainda pendentes |
| Áudio | Listener espacial, buses com volumes ao vivo, passos por distância ou marcadores e arquivos por superfície | Eventos confirmados por sequência resistem a snapshots sobrescritos; percepção/qualidade auditiva não validada |
| Importação | glTF/GLB, dependências locais, skins/clipes via Bevy, duração lida dos samples e fase dirigida pelo relógio físico | Marcadores sugeridos são editáveis; precisa validar uma coleção representativa de humanoides reais |
| Ragdoll | Sugestão editável de cápsulas/juntas baseada nos joints glTF; simulação e poses ligadas ao rig | Teste físico passa; retargeting e estabilidade visual de humanoides reais ainda pendentes |
| Configurações | Tipos Rust, volumes, resolução, VSync, sombras, janela/sem bordas, prévia por até 15 s e reversão | API confirmada/expirada testada; falhas reais de troca de dispositivo precisam de teste |
| Diagnóstico | Botão editor e atalho runtime, intervalo de quadro, FPS de loop, P99/1% low, RAM e métricas do filho | FPS efetivamente apresentado, GPU, VRAM, disco e rede ainda indisponíveis |
| Dados | Leitura tipada JSON, YAML, XML e TOON; substituição atômica JSON | Testes dos quatro formatos e arquivo corrompido |
| Assets | AssetStore sob demanda com orçamento CPU, sharing e liberação por referência | Ainda precisa integrar os budgets ao loader Bevy e à VRAM |
| Catálogo | Índice local recarregável com origem e licença; amostra CC0 Kenney com skin e Walk incluída | Origem, licença original e hashes preservados; demais itens permanecem externos |
| Rede | HTTP com cache/cancelamento/limite, WebSocket, QUIC com TLS, autoridade 60 Hz e limite de movimento | HTTP, WS e dois clientes QUIC reais em loopback testados; falta UI de sessão e jogo online integrado |
| Exportação | Runtime nativo + manifests base/cena + assets e projeto; empacotador por host, LTO e símbolos separados | Validação do pacote depende do build correspondente |
| Wasm | Núcleo compilado para wasm32-unknown-unknown | Não há exportação de jogo WebGL 2 neste marco |

## Requisitos ainda não entregues

1. Refinamento de ruído e desempenho do RT e validação efetiva de DLSS/FSR e Frame Generation 2×, incluindo composição da UI e caminhos de hardware pertinentes. A comparação controlada de reflexos já foi realizada.
2. Cache persistente de shaders/pipelines, geração de mipmaps/compressão por alvo e gestão efetiva de RAM/VRAM do loader gráfico.
3. Validação interativa do percurso completo de rampas e degraus, da interpolação e da edição de terreno com agentes ativos. Os testes geométricos e de simulação desses contratos passam; não substituem o percurso manual.
4. Revisão auditiva dos passos espaciais e ajuste dos marcadores de contato em humanoides reais. Seleção por superfície, variação de amostras, relógio, pausa e transporte dos eventos estão implementados e testados.
5. Fontes variáveis com configuração de eixos, texto 3D extrudado e ferramentas dedicadas de edição de animação/rig.
6. Concluir a exportação do jogo com seu módulo e a migração de estado privado no hot reload; completar seleção de bibliotecas/importadores/alvos. Projetos independentes, tela inicial e módulo em processo já estão implementados.
7. Ligação do transporte QUIC ao fluxo de sessão do editor/runtime, recuperação completa de reconexão e testes de dois jogadores através da UI.
8. Telemetria de GPU, apresentação, VRAM, disco e rede; medição controlada de inicialização, P99, impacto do overlay e descarregamento gráfico entre cenas.
9. Execução do CI e teste interativo em Linux e macOS Apple Silicon. Ter um workflow não comprova esses resultados.
10. Revisão visual final do FPS, noite, porta e interação completa. A janela nativa foi observada desbloqueada nas séries mais recentes; capturas antigas não comprovam a qualidade do lote atual.

## Validação histórica anterior à atualização para Bevy 0.20

Os resultados abaixo pertencem ao lote antigo; não são uma aprovação automática
dos arquivos atuais. Os builds e capturas recentes estão descritos acima.

- `cargo test --workspace --locked`: 45 testes aprovados (38 núcleo, 3 importação/instanciação de cena, 1 integração do processo e 3 rede).
- `cargo clippy --workspace --all-targets --locked -- -D warnings`: aprovado no fechamento.
- `cargo check -p tdark-core --target wasm32-unknown-unknown --locked`: aprovado.
- `python scripts/test_sync.py` e `python scripts/sync_instructions.py --check`: aprovados.
- Capturas de iterações ficam em `docs/captures`; o relatório de tour registra PIDs distintos, posição do jogador e métricas reais. As imagens intermediárias também documentam falhas encontradas, sem serem apresentadas como resultado final aprovado.
- Build Release Windows x64 concluído e empacotado com PDBs em ZIP separado. O runtime foi executado sem argumentos de projeto/cena em uma pasta de exportação e renderizou o cenário específico desse pacote.
- O teste `examples/tdark-sandbox/scripts/validate_footsteps.py` executa o runtime Release real, atravessa madeira/metal/pedra e decodifica as seis amostras selecionadas. Não representa audição humana. O relatório fica em `docs/captures/audio-events.json`.
- As sequências visuais incluem amanhecer/noite, inspetor, Play, pausa, navmesh e pisos por superfície. A composição do viewport HDR com a UI está corrigida. Iterações anteriores e a validação do executável exportado estão preservadas.


## 2026-12-05 — Instruções modulares

- Estado: funcional (organização documental). Detalhes do AGENTS distribuídos em 13 SPECS, índice `SPECS.md` e regras Cursor 001–013; entradas curtas sincronizadas pelo script existente. Novos temas entram no próximo número, sem renumeração.
- Economia: leitura de contexto limitada ao AGENTS; nenhuma captura, teste, build ou formatação. Restrições registradas nas entradas e SPECS 011/012.
- Evidência: geração com `python scripts/sync_instructions.py --source AGENTS.md` concluída; conferência de quantidade e destinos dos ponteiros no AGENTS. Aplicação contextual pelo Cursor não foi executada nesta tarefa; nenhum bloqueio documental identificado.

# Cobertura do plano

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

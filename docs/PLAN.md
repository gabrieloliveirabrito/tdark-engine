# Engine Rust open source com cenas prontas para jogar

## Editor, projetos e cenas

- Distribuir o editor compilado para Windows, Linux e macOS Apple Silicon sob licença dupla **MIT ou Apache-2.0**. O editor gerencia importadores, bibliotecas do projeto, alvos e opções de build. O executável do jogo inclui o runtime, os módulos habilitados, o código do jogo e seus assets.
- **Arquivo → Nova Cena** cria um terreno plano editável com colisão, quadriculado branco e cinza de **1 m × 1 m**, céu padrão, luz direcional e um ponto de surgimento. Instanciar o prefab de jogador configurado no projeto. Se o campo estiver vazio ou a referência for inválida, usar o `Living` cilíndrico com colisor em cápsula, controlador, câmera, `AudioListener`, fonte de áudio e passos. Sinalizar referências inválidas. A troca do prefab padrão afeta as próximas cenas.
- Oferecer câmera de jogo em primeira pessoa, terceira pessoa ou modo alternável. A terceira pessoa é o padrão. No modo alternável, o programador escolhe a perspectiva inicial e configura `ToggleCameraPerspective` no mapa de ações. A câmera de terceira pessoa evita obstáculos e o ouvinte acompanha a câmera ativa.
- Incluir seletor de projetos, abas, painéis encaixáveis, hierarquia, inspetor, câmera livre de edição, gizmos e escultura de terreno. Os menus serão **Arquivo, Editar, Configurações, Importar, Ajuda e Sobre**. O título mostra versão, sistema operacional e suporte a DLSS e ray tracing.
- Executar **Jogar, Pausar e Parar** no viewport com o runtime em processo separado. Durante o Play, permitir salvar as propriedades editáveis da cena inteira ou do objeto selecionado. Aplicar por ID persistente, gravar atomicamente e registrar no histórico de desfazer. Ao parar, descartar alterações temporárias que não foram aplicadas.

## Primitivas, iluminação e componentes

- Adicionar **Criar → Primitiva** na hierarquia, com cubo, plano quadrado, esfera, cilindro, cápsula e cone. Gerar as malhas indexadas pela engine, com normais, UVs e tangentes. Reutilizar a mesma malha entre instâncias com os mesmos parâmetros, oferecer níveis de tesselação e agrupar a renderização por malha e material quando possível. As cenas guardam o tipo e os parâmetros da primitiva, e o runtime gera cada variante usada uma vez. Oferecer colisor associado, usando formas analíticas onde disponíveis.
- Adicionar **Dia/Noite** ao inspetor de `Environment`. O usuário escolhe entre horário fixo e ciclo automático, ajusta a **hora inicial no formato `HH:MM`** e define quanto tempo real dura um dia completo. A cena nova começa às **12:00**, com horário fixo. O editor mostra uma prévia ao arrastar o horário. No Play e no executável, o mesmo relógio atualiza posição, cor e intensidade do sol, céu e iluminação ambiente. A API permite consultar a hora, ajustá-la e pausar o ciclo. Durante o Play, pausar o jogo também pausa o ciclo.
- Oferecer componentes de cena e renderização (`Transform`, `PrefabInstance`, `SpawnPoint`, `Camera`, `MeshRenderer`, `SkinnedMeshRenderer`, `LightingSource`, `Environment`, `Terrain`), áudio (`AudioSource`, `AudioListener`, `FootstepEmitter`), física (`RigidBody`, `Collider`, `Joint`, `CharacterController`, `Ragdoll`) e jogabilidade (`PlayerInput`, `Interactable`, `Animator`, `NavigationAgent`, `NavigationObstacle`). O `Collider` também pode operar como sensor.
- Gerar o inspetor a partir dos tipos Rust, com campos numéricos, texto, checkbox, ativação de entidades e referências tipadas por arraste. Usar composição para expor campos de `Living` em tipos como `Monster`. Componentes como `AudioSource` e `LightingSource` registram o objeto nos sistemas correspondentes.
- Usar `glam` para vetores 2D, 3D e 4D, quaternions e matrizes. Expor interpolação, projeção, conversões de coordenadas, normalização segura e primitivas geométricas. Usar Y para cima, XZ para o terreno e **1 unidade = 1 metro**. No `Transform`, mostrar posição local e mundial, altura do pivô sobre o terreno e dimensões físicas da malha e do colisor. Permitir editar tamanho em metros, manter proporção, encaixar na grade de 1 m e assentar o objeto no terreno.

## Física, navegação e APIs

- Usar Rapier com passo fixo de 60 Hz, interpolação, atrito, restituição e detecção contínua onde necessária. Pré-calcular colisores, dados do terreno e navmesh e reconstruir os blocos afetados por edições. Entregar controlador para rampas e degraus, empurrão de corpos, juntas, forças e eventos de contato.
- Expor raycast para primeiro impacto ou todos os impactos ordenados, interseção de formas, varredura de esfera ou cápsula e projeção no colisor mais próximo. Aceitar filtros por camada, entidade ignorada e sensores. Retornar entidade, colisor, ponto, normal e distância em metros. Usar essas consultas para interação, posicionamento, linha de visão e câmera.
- Sincronizar passos por deslocamento no chão para o cilindro e por marcadores de animação para humanoides. Selecionar o som pela superfície atingida. Oferecer navmesh com recálculo de rotas e desvio local, além de sugestão de ragdoll editável ao importar humanoides. A demonstração inclui caixa empurrável, porta com junta, aliado seguidor e inimigo que patrulha e persegue.

### Exemplo da API do jogo

```rust
#[derive(SceneType)]
struct Monster {
    #[base]
    living: Living,

    #[inspect]
    target: Option<EntityRef<Living>>,

    #[component]
    navigation: NavigationAgent,
}

fn preview_settings(game: &mut Game, draft: GameSettings) -> Result<(), SettingsError> {
    let preview = game.settings.apply_with_timeout(draft, Duration::from_secs(15))?;
    game.ui.show_settings_confirmation(preview);
    Ok(())
}
```

### Exemplo da API do editor

```rust
async fn save_selected_state(editor: &mut Editor) -> Result<(), EditorError> {
    let entity = editor.selection.require_one()?;
    let snapshot = editor.play_session.snapshot_entity(entity).await?;
    let change = editor.scene.prepare_editable_update(entity, snapshot)?;
    editor.save_scene_change(change)?;
    Ok(())
}
```

## Diagnóstico, renderização e distribuição

- **No editor**, um botão **Desempenho** na barra do viewport liga e desliga o painel de FPS e métricas, tanto na edição quanto no Play. Durante o Play, o painel mede o runtime do jogo. **No executável**, o overlay começa oculto e alterna com **Alt + Shift + F3**. Ambos usam a mesma coleta de métricas, com FPS renderizado e apresentado, 1% low, DLSS e Frame Generation, tempos de CPU e GPU, RAM, VRAM, disco, rede e latência quando disponível.
- Expor tipos Rust para configurações gráficas, modo de janela e volumes **Geral, Passos, Objetos, Música e Interface**. `apply_with_timeout` aplica a alteração provisoriamente, aguarda até **15 segundos** pela confirmação do jogador e restaura a configuração anterior em caso de expiração ou falha. **Alt + Enter** alterna tela cheia e janela sem bordas pela mesma API.
- Usar Vulkan no Windows e Linux e Metal no macOS. Entregar PBR HDR, caches persistentes de shaders e pipelines e sombras e reflexos por ray tracing conforme o hardware. Preparar mipmaps e compressão por alvo. Oferecer DLSS Super Resolution em GPUs NVIDIA compatíveis e Frame Generation 2× em Windows e Linux via DLSS ou FSR conforme suporte. Compor UI e overlay separadamente dos quadros interpolados.
- Incluir áudio espacial, UI responsiva por DPI, fontes variáveis, cache de glifos 2D e texto 3D extrudado. Importar glTF/GLB com esqueletos e clipes. Recomendar humanoides gratuitos com pele, roupas e animações em um índice aberto local e atualizável, com origem e licença verificáveis, sem conta, chave ou serviço pago.
- Gerar `Release` com LTO, símbolos separados e pacotes de conteúdo base e por cena. Carregar assets sob demanda com orçamentos de RAM e VRAM. Compartilhar leitura tipada de JSON, TOON, YAML e XML. Fornecer HTTP com cache e cancelamento, WebSocket e multiplayer autoritativo sobre QUIC, com erros tipados e tratamento explícito de falhas. Verificar a compilação do núcleo para Wasm e reservar a exportação **WebGL 2** para um marco posterior.

## Aceite da primeira versão

- Nos três sistemas, criar cenas com prefab válido, sem prefab e com referência inválida. Confirmar terreno de 1 m, colisão, movimento, câmera, áudio e passos. Testar medidas do `Transform`, encaixe na grade, referências por arraste, raycast e salvamento durante o Play.
- Criar várias instâncias de cada primitiva e verificar compartilhamento de malha, colisores, dimensões em metros e persistência após salvar e exportar. Confirmar que nenhuma malha externa é necessária para essas primitivas.
- Fixar horários de amanhecer, meio-dia e noite e verificar mudanças de céu, luz e sombras. Testar o ciclo automático ao passar pela meia-noite, a pausa e a consistência da hora inicial entre editor e executável.
- Testar o botão de métricas no editor e o atalho no jogo. Confirmar e deixar expirar configurações de vídeo. Validar ragdoll, interação física, recálculo de rota, sessão multiplayer com dois clientes e recuperação de falhas de I/O e rede.
- Medir tamanho do editor e do runtime, inicialização, RAM, VRAM, P99 de tempo de quadro e custo do overlay. Confirmar a liberação de assets ao trocar de cena e validar ray tracing, DLSS e Frame Generation em hardware compatível.

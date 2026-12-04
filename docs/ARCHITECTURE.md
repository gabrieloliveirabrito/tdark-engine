# Arquitetura

O editor e o executável usam Bevy 0.17.3 e egui 0.33, fixados por Cargo.lock. Não há fork de Bevy: o projeto implementa seus próprios contratos persistentes, malhas procedurais, consulta/simulação Rapier, navegação e fluxo de Play. A renderização raster e o carregamento glTF são fornecidos por Bevy/wgpu.

```mermaid
flowchart LR
    UI[Editor egui e painéis encaixáveis] --> Source[Cena editável + histórico]
    Source -->|initial.json| Runtime[Runtime filho Rapier 60 Hz]
    UI -->|input.json e edit.json| Runtime
    Runtime -->|snapshot.json: IDs e métricas| View[Viewport Bevy]
    Runtime -->|aplicação explícita| Source
    Source -->|temp + sync_all + rename| Disk[Cena JSON persistente]
    Core[Núcleo Rust portátil] --> UI
    Core --> Runtime
    Core --> Net[Autoridade QUIC opcional]
```

## Fronteiras

- O núcleo não depende de Bevy, janelas ou GPU. `SceneType` gera metadados estáticos dos campos; o inspetor genérico usa a representação serde desses tipos. `#[base]` descreve composição, exemplificada por `Monster` e `Living`.
- IDs são inteiros persistentes. Ao carregar, o alocador avança além do maior ID. Validação rejeita IDs repetidos, ciclos e pais ausentes, dimensões não positivas e terreno malformado.
- O Play usa arquivos JSON em um diretório de sessão local. A substituição é atômica e o runtime encerra após perda prolongada do heartbeat. Contadores preservam ações curtas entre leituras. Snapshots têm sequência própria, poses anterior/atual e fração do passo; o renderer interpola sem modificar a cena autoritativa. Esse transporte não é o protocolo multiplayer nem memória compartilhada.
- Aplicar o Play prepara uma cópia, valida e grava antes de trocar a cena editável e registrar seu estado anterior. A velocidade física não é aplicada como propriedade editável.
- Edições no Play são diferenças de campos contra a cena recebida. A mesclagem preserva movimento físico ocorrido durante a edição, inclusive em outros campos da mesma entidade. O runtime valida antes de reconciliar os atores; recusa alterações inválidas sem derrubar a sessão e devolve a confirmação ou erro por sequência.
- Rapier usa cápsula cinemática, autostep, snap ao solo, CCD nos corpos dinâmicos, impulso de empurrão e juntas revolutas. Terreno, renderização e navegação compartilham a triangulação e o bake em blocos de 8 × 8 células. Hashes locais substituem somente blocos afetados, incluindo os dois lados de uma borda. Alterações preservam corpos e juntas intactos. Consultas têm uma BVH própria, sem consumir os marcadores internos do passo físico.
- A navmesh recorta triângulos do terreno pelos obstáculos expandidos pelo raio do agente, rejeita declives excessivos e conecta portais sobrepostos entre polígonos e blocos. A* escolhe o corredor; visibilidade contínua simplifica a rota sobre a superfície. A geometria é refeita por blocos e a conectividade global é reindexada quando ela muda. Rotas impossíveis permanecem paradas até uma revisão relevante. O desvio local considera velocidades previstas de agentes e a superfície navegável.
- Animações têm duração real do clip e tempo acumulado na simulação. Marcadores de contato usam segundos locais, incluindo wrap e reprodução reversa. O renderer posiciona o clip pela mesma fase dos snapshots. Passos exigem movimento no chão; sem Animator, acumulam distância. Cada evento guarda posição, superfície, arquivo e sequência. A fila persiste até confirmação do editor e tem limite com contagem explícita de perdas. Fontes em reprodução recebem os volumes de seu bus a cada quadro, inclusive durante prévia/reversão das configurações.
- Caches de mesh são indexados por tipo/tesselação; materiais por seus parâmetros. Instâncias usam handles compartilhados. A renderização final é agrupada pelo renderer Bevy quando elegível. AssetStore oferece orçamento de CPU com referências contadas; o loader gráfico ainda precisa ser conectado aos limites de RAM/VRAM do projeto.
- O servidor QUIC aceita ações sequenciadas, fixa velocidade máxima e devolve snapshots da autoridade. Certificados são explicitamente confiados pelo cliente. A API atual é uma base local, sem descoberta, autenticação ou matchmaking.
- As capturas da raiz de `docs/captures` mostram o framebuffer composto com viewport e UI. As pastas de iteração preservam as versões anteriores, inclusive falhas corrigidas. Não são mockups.

## Fontes técnicas

- [Bevy 0.17.3](https://docs.rs/bevy/0.17.3/bevy/)
- [bevy_egui 0.38](https://docs.rs/bevy_egui/0.38.0/bevy_egui/)
- [Rapier 0.30.1](https://docs.rs/rapier3d/0.30.1/rapier3d/)
- [egui_dock 0.18](https://docs.rs/egui_dock/0.18.0/egui_dock/)

O índice de assets aponta para a [edição gratuita dos personagens Quaternius](https://quaternius.com/packs/universalbasecharacters.html), cuja página declara CC0; edições pagas e licenças diferentes não são incluídas no pacote. Uma amostra [Kenney Animated Characters Protagonists](https://kenney.nl/assets/animated-characters-protagonists), também CC0, está incluída com sua licença e proveniência em `examples/tdark-sandbox/assets/kenney`. A preparação apenas atribui uma skin do pacote ao GLB; preserva os 45 joints e os buffers de animação.

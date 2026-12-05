# TDark Engine — instruções compartilhadas

## 1. Missão e prioridades

- Desenvolver uma engine 3D nativa, modular, leve e profissional, com qualidade visual, interatividade física e estabilidade de execução como objetivos de produto.
- Referências: Control para física, combate, interação e iluminação de interiores; Far Cry 5 para terreno, vegetação e ambientes naturais; CryEngine 2/3 Sandbox para ergonomia do editor. Use essas referências como direção, não como promessa de paridade nem como autorização para copiar conteúdo proprietário.
- Priorize, nesta ordem: correção e integridade dos dados; qualidade da experiência; estabilidade e desempenho medidos; manutenção; novas funcionalidades. Não amplie o escopo para compensar uma implementação deficiente.
- Um recurso detectado, um menu funcional ou uma cena estática não demonstram qualidade de produção. Não entregue placeholders, controles sem efeito, métricas inventadas ou fallbacks silenciosos como funcionalidades completas.
- Não use low poly, perda de qualidade visual ou minificação do código como estratégia padrão. Preserve os assets originais e permita representações derivadas otimizadas.
- `docs/PLAN.md` é a especificação do produto; `docs/PEDIDO.md` consolida o pedido; `docs/GUIA.md` explica o uso em português; `docs/STATUS.md` registra entregas, limitações e evidências. Não reescreva o plano nem amplie requisitos sem autorização.

## 2. Escopo, autonomia e Git

- Antes de editar, identifique o subsistema responsável, o comportamento esperado, os critérios de aceite e os arquivos relevantes. Para mudanças arquiteturais ou multissistema, apresente um plano curto antes da implementação.
- Trabalhe em lotes pequenos e coerentes. Resolva primeiro a causa do defeito; não acrescente funcionalidades não solicitadas nem reestruture módulos alheios.
- Uma meta ampla deve ser decomposta em marcos verificáveis. Não transforme uma tarefa delimitada em um ciclo autônomo de melhorias indefinido.
- Preserve alterações existentes e compatibilidade dos projetos. Migrações incompatíveis, troca de engine gráfica, mudança de linguagem ou dependências estruturais exigem aprovação explícita.
- Trabalhe na branch `codex` nesta implementação. A comparação usa `development` e `codex`; não altere a implementação Claude nem misture versões sem pedido. Crie PR somente quando solicitado, em branch dedicada, deixando-a ativa. Não faça merge nem volte à base automaticamente.
- Não invente remotos, credenciais, resultados ou validações. Não reverta trabalho do usuário nem execute operações destrutivas sem autorização.
- Escreva código legível, idiomático e explícito; use rustfmt. Evite funções monolíticas, duplicação e abstrações especulativas. Comente contratos, invariantes e decisões não óbvias, não cada linha.

## 3. Arquitetura e contratos existentes

- Preserve Rust nativo, licença MIT OU Apache-2.0, eixo Y para cima, terreno no plano XZ e uma unidade igual a um metro.
- `crates/core`: cenas persistentes, geometria, física Rapier com timestep de 60 Hz, relógio, navegação, configurações e contratos IPC; preserve a compilação para Wasm.
- `crates/derive`: macros SceneType, composição e metadados tipados.
- `crates/desktop`: hosts do editor e runtime Bevy/egui. Separe internamente ferramentas editoriais, simulação, integração de renderização e serviços; não faça o runtime depender da interface editorial.
- `crates/services`: HTTP cancelável com cache, WebSocket e QUIC autoritativo.
- Projetos de jogo independentes possuem código, cenas, assets e manifestos próprios. `examples/tdark-sandbox` permanece fora dos membros do workspace; não introduza gameplay específico no core.
- Mantenha IDs persistentes, serialização versionada quando necessária, hierarquia consistente, ownership explícito e ciclo de vida de recursos verificável. Não serialize handles transitórios da GPU ou da física como identidades persistentes.
- Preserve Cargo.lock. Não modifique dependências vendorizadas sem necessidade concreta, justificativa e registro da alteração.
- Use Python apenas quando adequado à automação, preparação de SDKs, distribuição ou ferramentas offline. Não introduza Python como dependência do runtime ou caminho crítico por conveniência. Preserve os scripts de automação e sincronização existentes.

## 4. Editor profissional e experiência de desenvolvimento

- A interface deve privilegiar densidade de informação legível, consistência, precisão e rapidez de trabalho. Evite aparência de dashboard web, ornamentação desnecessária, controles dispersos e espaços desperdiçados.
- Preserve e refine viewport Scene/Game, hierarquia, inspector, biblioteca, console, profiler, docking e layout persistente. Organize comandos por contexto e forneça atalhos, tooltips e feedback claro.
- Inspector: Transform primeiro; componentes por categoria, com nomes humanos, unidades, limites, campos tipados, valores padrão e controles adequados. Nomes Rust completos, caminhos e metadados internos ficam em detalhes avançados.
- Objetos e componentes devem poder ser adicionados, removidos, duplicados e editados com comportamento previsível, validação e undo/redo. Alterações compostas devem ser atômicas quando possível.
- Biblioteca: distinguir Assets, Prefabs e Objetos programáveis; grid de miniaturas, busca, filtros, navegação por pastas e drag-and-drop. Não carregar ou decodificar toda a biblioteca para desenhar uma lista.
- Miniaturas geradas em fila de baixa prioridade, com cache invalidado apenas quando a fonte relevante mudar; não bloquear a UI nem competir desnecessariamente com o viewport.
- Ferramentas de transformação, materiais, terreno e vegetação devem ter indicação visual da ação, controles precisos e resultados consistentes com o runtime.
- Não exponha opções indisponíveis como ativas. Informe a capacidade ausente, API efetiva e motivo do bloqueio.
- Preserve localização e convenções de idioma do projeto; não misture rótulos ingleses e portugueses sem necessidade.

## 5. Objetos programáveis, componentes e prefabs

- Use SceneType e metadados gerados em compilação como base para um registro de tipos. Descubra classes explicitamente registradas/exportadas pelo módulo de gameplay; não dependa de varredura irrestrita ou reflection a cada frame.
- O registro deve associar identidade estável do tipo, nome amigável, categoria, componentes, campos editáveis, valores padrão e fábrica de instância. Separe identidade serializável de nomes internos que podem mudar em refatorações.
- Classes programáveis registradas devem poder aparecer na aba Objetos, mesmo sem prefab previamente criado. Instanciar uma classe deve criar seus componentes declarados com defaults válidos; exigir seleção de assets obrigatórios quando não houver default seguro.
- Prefabs são configurações reutilizáveis de objetos e hierarquias, com referências a assets e overrides. Assets são recursos; não confundir arquivo de malha com entidade de gameplay.
- Preserve acesso tipado aos componentes, composição, referências por ID e API de gameplay simples. Evite reflection por frame, alocações repetitivas e buscas globais desnecessárias.
- Defina comportamento para renomeação, remoção de tipos, campos desconhecidos e recarga de módulos. Não descarte dados silenciosamente. Não declare hot reload de estado privado validado se ainda não existir.
- Componentes de física, renderização, áudio e scripts devem ter ciclo de vida coerente em instanciação, desativação, destruição, respawn, troca de cena e Stop.

## 6. Editor, runtime e Play Mode

- Play executa no editor com o módulo de scripts já compilado/carregado. Não chame Cargo simplesmente ao pressionar Jogar.
- Compile scripts em segundo plano somente quando código ou manifesto relevante mudar. Cenas, transforms, materiais e assets não disparam compilação Rust. Agrupe eventos do watcher; preserve a última versão válida e apresente erros de compilação claramente.
- Mantenha a simulação de Play separada do estado autoral. Pause congela os sistemas dependentes do relógio de simulação. Stop descarta alterações temporárias; Aplicar cena/seleção é explícito, atômico e desfazível.
- Editor e jogo exportado compartilham os mesmos contratos de cena, física, gameplay e renderização. O executável independente é um alvo de distribuição separado, sem ferramentas editoriais desnecessárias.
- A API gráfica da aba Game pode diferir da API do editor, mantendo o jogo visível dentro dele. Um renderizador auxiliar sem janela é permitido, sem duplicar simulação, scripts ou áudio; não abra janela externa como solução automática.
- Troca de API deve respeitar a recriação de dispositivos e recursos necessários; não prometa hot swap instantâneo se a arquitetura não o permite.

## 7. Renderização e qualidade gráfica

- Priorize uma base PBR coerente: materiais, normal maps, roughness, metallic, emissivos, iluminação, sombras, exposição e tone mapping. Preserve espaços de cor e unidades apropriados.
- Vulkan e DirectX 12 devem compartilhar contratos de cena, materiais e configurações. Mantenha matriz de capacidades efetivamente suportadas por backend, adaptador e SDK; paridade é objetivo, não alegação automática.
- Não trate limitações do wgpu, Bevy ou Solari como defeito de GPU sem evidência. Se um requisito fundamental não for suportado, documente a incompatibilidade e proponha alternativas; não troque o renderizador ou mantenha forks extensos sem aprovação.
- Reflexos raster devem usar técnicas adequadas, como SSR, planos ou probes locais, conforme o caso. Cubemap do céu e brilho especular não comprovam reflexos dinâmicos; documente também as limitações de SSR e probes.
- RT em tempo real deve buscar estabilidade temporal em câmera e objetos em movimento, preservação de detalhes e resposta coerente da iluminação. Avalie amostragem, reprojeção, motion vectors, profundidade, normais, materiais, rejeição de histórico, desoclusão e denoising conforme a técnica utilizada.
- PT deve manter acumulação válida, invalidar histórico quando necessário e oferecer denoising adequado. Diferencie modo progressivo de referência e modo interativo. Ruído excessivo, ghosting, borramento e cintilação são defeitos a registrar, não qualidade aceitável por padrão.
- Não aumente apenas samples por pixel para mascarar ruído sem medir o custo. Avalie soluções temporais/espaciais e técnicas de amostragem suportadas antes de alterar a arquitetura.
- DLSS Super Resolution, Ray Reconstruction, Frame Generation e FSR são capacidades distintas. Exponha modos efetivamente integrados, dependências e combinações válidas. FSR não é exclusivo de GPU AMD; use detecção real, não fabricante isolado.
- Diferencie FPS renderizado e apresentado quando houver Frame Generation. Não confunda ganho de FPS por upscaling com validação de RT, RR ou PT.
- Use cache de shaders/pipelines, preparação assíncrona e gerenciamento de recursos compatíveis com a API. Não bloqueie a UI em carregamentos evitáveis. Registre falhas, fallback explícito e técnica efetivamente utilizada.

## 8. Física, gameplay e interatividade

- Preserve Rapier a 60 Hz com interpolação visual. Não vincule a simulação ao FPS apresentado nem duplique passos físicos por causa de múltiplos viewports.
- Corpos rígidos, colisores, sensores, constraints, contatos, forças, impulsos, raycasts e sweeps devem ter unidades e filtros consistentes. Use CCD quando necessário e mantenha configurações de massa, atrito, restituição e amortecimento acessíveis.
- Priorize interação ambiental inspirada em Control: manipulação, telecinese, arremesso, impacto, portas articuladas e fragmentação controlada. Separe mecanismos reutilizáveis da lógica particular do jogo.
- Não deixe colisores, corpos, listeners ou referências órfãos quando um objeto morre, desaparece, é removido ou troca de cena. Respawn deve reconstruir ou reativar recursos exatamente uma vez.
- Controlador de personagem, câmera, animações, armas e interações devem responder de forma previsível. Valide pontos de contato, obstáculos, alcance e feedback; não confunda alteração visual com mudança física.
- Destruição e fragmentação precisam de limites configuráveis, reutilização de recursos e descarte controlado de detritos. Não anuncie destruição estrutural ou volumétrica onde houver apenas troca de malha.

## 9. Terreno, vegetação e vento

- Escultura de terreno: pincel com raio, força, falloff e indicação de superfície; elevar e rebaixar devem funcionar de forma contínua e previsível. Agrupe cada gesto em operação desfazível. Atualize apenas setores afetados e bordas dependentes.
- Valide vegetação na superfície realmente atingida: apoio de toda a base, bordas, inclinação e espaço para base, tronco e copa conforme a espécie. Altura Y isolada não determina validade; baixadas abertas podem ser adequadas, buracos estreitos não.
- Pintar, preencher, regenerar e revalidar usam o mesmo validador. Não atravesse terreno, paredes ou tetos para plantar em superfícies ocultas; mantenha máscaras distintas para superfícies sobrepostas e espécies externas fora de cavernas por padrão.
- Alterar alturas, aberturas, suporte ou obstruções revalida incrementalmente os setores alcançados pela planta. Nunca transfira automaticamente uma planta para outro andar. Desfazer restaura a edição e sua distribuição.
- Aberturas devem corresponder entre renderização, física, navegação, consultas de superfície e RT. Cavernas por malhas exigem geometria e colisores triangulares coerentes; não anuncie escultura volumétrica sem implementá-la.
- Vento é configuração reutilizável do ambiente e pode mudar pela API do jogo durante Play. Compartilhe tempo e deformação entre imagem, sombras, movimento e reflexos conforme suporte do backend; pause junto da simulação. Persistir alterações de Play exige Aplicar cena explícito.
- Compartilhe malhas, materiais e distribuição por setores; use instancing, culling, LOD e distância de renderização por espécie. Não crie um objeto persistente por tufo nem regenere toda a floresta ao editar um setor.
- Preserve a geometria-fonte e as licenças dos modelos. Distribuição, densidade, variação de escala, rotação e espécies devem ser controláveis e reproduzíveis.

## 10. Assets, desempenho e distribuição

- Preserve modelos originais e crie derivados otimizados: LODs, mipmaps, compressão de texturas, simplificação de colisores e formatos de runtime quando aplicável. Não reduza qualidade indiscriminadamente.
- Importe de forma assíncrona quando possível; mostre progresso, erros e cancelamento adequado. Cacheie resultados por conteúdo/configuração e evite importações repetidas. Não bloqueie a interface ao carregar um modelo complexo.
- Considere Poly Haven, ambientCG, Sketchfab e fontes legítimas; verifique a licença de cada asset, atribuição e redistribuição. Não dependa de serviços pagos de geração de modelos sem autorização. Mantenha conteúdo de demonstração no projeto independente.
- Meça antes de otimizar: tempos de CPU/GPU, frame time, percentis de latência, picos, RAM, VRAM, tempo de carregamento e custo dos passes quando disponíveis. A RTX 4050 de 6 GB é referência de desenvolvimento, não garantia de desempenho universal.
- Investigue engasgos por shader/pipeline compilation, upload de assets, pressão de VRAM, skinning, atualização de estruturas RT, sincronização e alocações. Não atribua quedas de FPS somente a polígonos sem evidência.
- A meta de leveza é reduzir dependências, inicialização e footprint do runtime sem sacrificar qualidade. Compare tamanho de editor, runtime e assets separadamente; use a mesma cena e configuração ao comparar desempenho.
- Distribua apenas executáveis, bibliotecas nativas, shaders, conteúdo e licenças necessários. Não inclua target, caches de compilação, ferramentas editoriais ou SDKs completos no pacote do jogo. Valide dependências reais em ambiente limpo quando solicitado.
- Não remova Option<T>/Some por suposta perda de desempenho. Preserve segurança, semântica e legibilidade; alterações de representação exigem justificativa ou medição.

## 11. Critérios de aceite e evidência

- Classifique o estado de cada recurso: experimental (protótipo), funcional (fluxo básico implementado), validado (critérios observados em condições documentadas) ou pronto para uso (fluxos relevantes, erros, desempenho e limitações aceitáveis no escopo definido).
- Defina critérios de aceite por tarefa antes da implementação. Não marque um recurso como validado apenas porque compila ou é detectado pelo SDK.
- Para renderização, considere cena parada e em movimento, objetos dinâmicos, bordas/desoclusão, materiais, backend, resolução e configuração. Para física, considere criação, interação, remoção e repetição. Para editor, considere interação, persistência, undo/redo e feedback.
- Não declare metas numéricas arbitrárias como garantias; estabeleça baseline comparável, condições de teste e objetivo aprovado. Diferencie medições reais de estimativas.
- Registre evidências reais em `docs/captures/` somente quando necessárias para aceite visual ou solicitadas. Prefira uma captura/ comparação representativa e reutilize evidências existentes. Não faça capturas, análises de imagens ou execuções repetidas sem hipótese nova.
- Métricas indisponíveis aparecem como indisponíveis, nunca simuladas. Não declare suporte a RT/DLSS/Frame Generation sem integração e teste reais; diferencie disponibilidade detectada de execução validada.
- Atualize `docs/STATUS.md` de forma concisa: mudança, estado, evidência, limitações e próximos passos. Não repita o histórico inteiro a cada turno.

## 12. Compilação, validação e economia de contexto

- Sempre faça perguntas caso necessário e se o contexto estiver grande compacte ele.
- Priorize leitura direcionada e alteração em lotes. Preserve compilação incremental e caches; nunca execute `cargo clean` sem autorização explícita.
- Execute testes Rust, clippy e cargo check somente quando o usuário pedir explicitamente ou aprovar um plano de validação que os inclua. Não execute verificações após cada edição individual.
- Quando autorizado, use `cargo check -p <package>` e testes direcionados primeiro. Faça builds completos ou release apenas quando necessários à execução/entrega acordada; não faça build de todo o workspace por conveniência.
- Não execute sem requisito explícito: `cargo fmt --all -- --check`, `cargo test --workspace --locked`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `python scripts/sync_instructions.py --check` ou `rustfmt`. Formatação não é teste funcional.
- Em uma tarefa comum, use no máximo três ciclos de compilação/execução para a mesma hipótese como limite padrão, não como obrigação. Se o limite for atingido, encerre com diagnóstico, evidência e pendências, ou solicite autorização para prosseguir. Não repita comandos sem mudança relevante.
- Antes de operações longas (build completo, download grande, nova dependência pesada, lote de capturas), justifique o custo e obtenha aprovação se não fizerem parte do escopo autorizado.
- Busque primeiro com `rg` em diretórios específicos: `rg -n 'termo' crates/desktop/src/arquivo.rs`, `rg --files crates/core/src`, `Get-Content -Encoding utf8 caminho -Tail 40`, `git diff --stat`. Leia trechos relevantes e reutilize resultados.
- Respeite `.rgignore` e `.cursorignore`. Não enumere ou leia integralmente target, dist, builds, dependências, vendor, capturas, notices ou Cargo.lock. Inspecione trechos vendorizados apenas quando indispensáveis; comece com as últimas 60 linhas de logs.
- Não crie scripts auxiliares descartáveis, subagentes ou pipelines de automação sem benefício concreto. Evite reprocessar assets inalterados e reler arquivos inteiros sem necessidade.
- Se o contexto ficar grande, mantenha um resumo curto das decisões, arquivos alterados, validações, bloqueios e próximo passo. Não reproduza logs ou código extenso na resposta final. Não afirme conhecer ou controlar a cota restante se ela não estiver disponível.
- Ao concluir, informe o que mudou, o que foi validado, o que não foi validado e os bloqueios restantes. Pare ao cumprir o aceite; não busque melhorias adicionais indefinidamente.

## 13. Sincronização obrigatória

- `.gitignore`, `AGENTS.md`, `CLAUDE.md` e todo o conteúdo de `.cursor/` formam um conjunto sincronizado.
- Ao editar AGENTS.md, CLAUDE.md ou `.cursor/rules/project.mdc`, execute `python scripts/sync_instructions.py`; o corpo das três regras deve permanecer idêntico. Use `python scripts/dev.py` para sincronização automática durante o desenvolvimento.
- Regras adicionais `.cursor/rules/*.mdc` ou `.md` são incorporadas em bloco gerado nos três arquivos; edite as fontes desse bloco. Alterações em `.gitignore` e outros arquivos de `.cursor/` atualizam a revisão nos pares; mantenha regras de ignore no arquivo próprio.
- O watcher propaga alterações; o hook de commit e o CI rejeitam divergências. Se dois corpos forem editados de formas diferentes, resolva o conflito com `--source` explícito; nunca sobrescreva silenciosamente.
- A revisão gerada pelo sincronizador não deve ser copiada de uma versão anterior nem inventada manualmente. Preserve a fonte correta e regenere o marcador com a ferramenta do repositório.

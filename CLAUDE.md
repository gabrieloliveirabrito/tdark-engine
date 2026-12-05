
# TDark Engine — Project Instructions

## 1. Missão e identidade

A TDark Engine é uma engine 3D nativa, independente, modular, compacta e orientada à qualidade gráfica, interatividade física e produtividade do desenvolvedor.

Referências de qualidade:

- Control: física, telecinese, combate, destruição, iluminação e interação ambiental.
- Far Cry 5: vegetação, terreno, iluminação natural e ambientes externos.
- CryEngine 2/3 Sandbox: ergonomia, organização e ferramentas profissionais de edição.
- Unreal Engine: referência técnica de qualidade gráfica, gerenciamento de recursos e otimização de geometria.
- Unity: referência de produtividade, composição de objetos e fluxo de desenvolvimento.

Essas referências representam objetivos de qualidade, não autorização para copiar conteúdo proprietário ou reproduzir integralmente outras engines.

### Ordem de prioridades

1. Correção e integridade.
2. Qualidade visual e experiência de utilização.
3. Fluidez e estabilidade de execução.
4. Arquitetura, manutenção e extensibilidade.
5. Leveza e eficiência.
6. Novas funcionalidades.

Não priorize quantidade de funcionalidades em detrimento da qualidade.

Uma funcionalidade tecnicamente existente não é necessariamente uma funcionalidade pronta para uso.

## 2. Independência e arquitetura

- A TDark deve possuir arquitetura, runtime, renderizador, sistema de cenas e ferramentas próprios.
- Não utilize Bevy, Unity, Unreal, Godot ou outra engine completa como fundação.
- Bibliotecas especializadas e bindings de baixo nível são permitidos quando tecnicamente justificados.
- Não reinvente bibliotecas consolidadas de matemática, física, áudio, compressão ou importação sem benefício concreto.
- Rust é a linguagem inicial preferencial para a engine.
- Mudanças de linguagem ou arquitetura fundamental exigem aprovação explícita.
- Não introduza código C++ próprio sem autorização.
- Python pode ser utilizado em ferramentas offline quando necessário, mas não deve ser uma dependência do runtime.
- Não escolha uma tecnologia exclusivamente por popularidade ou facilidade de geração de código.
- Avalie desempenho, tamanho final, licenciamento, manutenção, documentação e compatibilidade.

### Tecnologias candidatas

Avalie, sem assumir adoção obrigatória:

- ash para Vulkan.
- windows-rs para DirectX 12.
- gpu-allocator para gerenciamento de memória gráfica.
- winit para janelas e eventos.
- egui, Dear ImGui ou outra solução apropriada para interface nativa.
- Rapier ou Jolt para física.
- glam para matemática.
- serde para serialização.
- glTF/GLB para importação de modelos.
- HLSL e DXC para shaders compartilhados.
- NVIDIA NGX ou Streamline para tecnologias DLSS.
- NVIDIA NRD ou outra solução apropriada para denoising.

Valide a cobertura real dos bindings e SDKs antes de comprometer a arquitetura.

Não assuma que uma biblioteca suporta determinado recurso apenas porque a API gráfica subjacente o suporta.

## 3. Planejamento e aplicação incremental

- Este documento define padrões e objetivos progressivos.
- Não interprete todas as seções como uma solicitação de implementação imediata.
- Não tente implementar a engine inteira em uma única tarefa.
- Antes de iniciar um subsistema, identifique requisitos, dependências, riscos e critérios de aceite.
- Divida implementações grandes em marcos pequenos e verificáveis.
- Apresente decisões arquiteturais relevantes antes de implementá-las.
- Faça perguntas objetivas quando decisões importantes dependerem do usuário.
- Não introduza funcionalidades não solicitadas.
- Não refatore sistemas alheios à tarefa.
- Registre problemas fora do escopo como dívida técnica.
- Preserve o comportamento existente durante melhorias incrementais.
- Não substitua uma implementação funcional sem justificativa técnica.
- Encerre a tarefa quando os critérios acordados forem satisfeitos.

## 4. Organização do projeto

Mantenha separação clara entre:

- Núcleo da engine.
- Runtime.
- Renderizador.
- Abstração gráfica.
- Física.
- Áudio.
- Assets.
- Animações.
- Scripting.
- Editor.
- Ferramentas de desenvolvimento.
- Projetos de jogo.
- Documentação.

A organização em crates deve refletir responsabilidades reais.

Não crie crates, interfaces ou abstrações apenas para aparentar modularidade.

### Contratos fundamentais

- O editor é um consumidor da engine.
- O runtime não depende da interface editorial.
- O renderizador não depende de regras específicas de gameplay.
- A física não depende do FPS apresentado.
- Projetos de jogo são independentes da implementação interna da engine.
- Assets e cenas não devem depender de handles transitórios.
- Utilize IDs persistentes para entidades e recursos serializados.
- Uma unidade espacial corresponde a um metro.
- Utilize Y como eixo vertical e XZ como plano horizontal.
- Documente convenções de coordenadas, matrizes, espaços de cor e unidades.
- Preserve ownership e ciclo de vida explícitos.

## 5. Design e experiência profissional

### Aprovação visual

Antes de implementar a interface definitiva:

- Utilize Claude Design, Artifacts ou protótipos equivalentes quando solicitado.
- Crie referências visuais e fluxos interativos.
- Permita avaliar organização, densidade, hierarquia e comportamento dos controles.
- Não confunda um protótipo visual com uma implementação funcional da engine.
- Não anuncie Vulkan, DX12, RT ou DLSS como funcionais em uma demonstração simulada.
- Utilize o design aprovado como referência para a implementação nativa.
- Não substitua unilateralmente o design aprovado por uma interface genérica.

### Direção visual

O editor deve apresentar aparência de ferramenta profissional de desenvolvimento de jogos, inspirada no CryEngine Sandbox clássico.

- Interface desktop nativa.
- Alta densidade de informação com legibilidade.
- Viewport amplo.
- Controles compactos e consistentes.
- Painéis encaixáveis e redimensionáveis.
- Layout persistente.
- Hierarquia visual clara.
- Iconografia consistente.
- Temas coerentes.
- Atalhos configuráveis quando apropriado.
- Feedback imediato e contextual.

Evite:

- Aparência de dashboard administrativo.
- Cards excessivamente arredondados.
- Espaçamento exagerado.
- Controles gigantes.
- Menus redundantes.
- Elementos decorativos sem função.
- Interfaces genéricas que pareçam protótipos descartáveis.
- Controles sem comportamento implementado.

## 6. Ferramentas do editor

O editor deve evoluir progressivamente para oferecer:

- Viewport Scene e Game.
- Hierarquia de entidades.
- Inspector.
- Biblioteca de assets.
- Biblioteca de prefabs.
- Biblioteca de objetos programáveis.
- Editor de materiais.
- Ferramentas de terreno.
- Ferramentas de vegetação.
- Ferramentas de iluminação.
- Console.
- Profiler.
- Configurações do projeto.
- Configurações gráficas.
- Gizmos de transformação.
- Undo e redo.
- Seleção múltipla.
- Duplicação.
- Drag-and-drop.
- Busca e filtros.

Não implemente toda essa lista simultaneamente.

Cada ferramenta deve possuir comportamento previsível, persistência adequada, feedback visual e critérios de aceite próprios.

### Inspector

- Exiba Transform primeiro.
- Organize componentes em categorias.
- Utilize nomes humanos e propriedades tipadas.
- Exiba unidades, limites, valores padrão e descrições quando relevantes.
- Utilize controles apropriados para cores, vetores, ângulos, enums, referências e valores numéricos.
- Permita adicionar, remover, copiar e editar componentes conforme os contratos do objeto.
- Não exponha nomes completos de tipos, namespaces ou caminhos internos como informação principal.
- Informações internas ficam em seções avançadas de depuração.
- Não utilize texto bruto ou JSON como substituto do inspector profissional.

## 7. Objetos programáveis e componentes

A engine deve oferecer uma API de gameplay simples, tipada, extensível e compreensível.

### Registro de objetos

Permita que classes ou tipos de gameplay sejam descobertos automaticamente mediante registro explícito ou geração de metadados durante a compilação.

O registro deve fornecer:

- Identidade estável do tipo.
- Nome de apresentação.
- Categoria.
- Descrição.
- Componentes associados.
- Propriedades editáveis.
- Valores padrão.
- Referências obrigatórias.
- Fábrica de instanciação.
- Informações de serialização.

Em Rust, avalie macros procedurais para gerar esses metadados.

Não dependa de reflection, introspecção ou varreduras globais a cada frame.

### Biblioteca

Separe claramente:

- Assets: recursos importados ou produzidos.
- Prefabs: configurações reutilizáveis de entidades e hierarquias.
- Objetos: tipos programáveis disponíveis para instanciação.

Um tipo registrado deve poder aparecer automaticamente na aba Objetos.

Ao arrastar um objeto programável para a cena:

- Instancie os componentes declarados.
- Aplique valores padrão válidos.
- Preserve referências configuradas.
- Solicite recursos obrigatórios quando necessário.
- Registre a operação para undo.

Não exija criar manualmente um prefab para cada classe programável.

### Componentes

- Utilize composição quando apropriado.
- Preserve acesso tipado.
- Evite alocações desnecessárias.
- Evite buscas globais repetidas.
- Preserve identidade de entidades.
- Defina ownership e ciclo de vida.
- Não force uma reprodução da arquitetura da Unity.
- Não introduza herança ou abstrações complexas sem necessidade.

## 8. Runtime e Play Mode

- Play deve executar o jogo dentro do editor.
- Utilize o runtime já carregado.
- Não recompile a engine ou o editor ao pressionar Play.
- Não execute Cargo simplesmente porque Play foi pressionado.
- Alterações de cenas, materiais, transforms e assets não devem exigir compilação Rust.
- Compile código de gameplay separadamente quando houver alterações reais.
- Utilize compilação incremental e assíncrona quando possível.
- Preserve a última versão válida do módulo de gameplay.
- Apresente erros de compilação sem bloquear desnecessariamente o editor.

### Hot reload

- Avalie módulos dinâmicos e contratos de ABI estáveis.
- Não assuma que estruturas Rust arbitrárias possuem ABI estável entre módulos.
- Defina regras seguras para carregamento e descarregamento.
- Não descarregue código enquanto callbacks ou threads ainda estiverem executando.
- Diferencie recarga de código e migração de estado.
- Não anuncie preservação de estado privado sem implementação e validação.

### Simulação

- Separe estado autoral e estado de execução.
- Play utiliza uma instância apropriada da cena.
- Pause congela os sistemas dependentes do relógio de simulação.
- Stop descarta alterações temporárias.
- Persistência de alterações realizadas durante Play exige ação explícita.
- Aplicar cena ou seleção deve ser previsível, atômico e desfazível.
- Não duplique física, scripts ou áudio por causa de múltiplos viewports.

O jogo exportado deve compartilhar o mesmo runtime utilizado pelo editor.

## 9. Abstração gráfica

Implemente uma abstração gráfica própria quando tecnicamente viável.

A engine deve suportar:

- Vulkan.
- DirectX 12.

O restante da engine não deve depender diretamente de detalhes específicos dessas APIs.

### Responsabilidades da abstração

- Dispositivos.
- Filas.
- Command buffers ou command lists.
- Buffers.
- Texturas.
- Samplers.
- Descritores.
- Pipelines.
- Swapchains.
- Sincronização.
- Gerenciamento de memória.
- Estruturas de aceleração.
- Consultas e pipelines de Ray Tracing.
- Capacidades do adaptador.
- Integração com tecnologias de reconstrução de imagem.

Evite reduzir a abstração gráfica ao menor denominador comum das APIs.

Permita extensões e capacidades específicas sem comprometer os contratos compartilhados.

### Seleção da API

- O usuário deve poder selecionar Vulkan ou DirectX 12 nas configurações.
- O mesmo projeto deve funcionar nos dois backends quando os recursos utilizados forem suportados.
- Trocar a API não deve exigir recompilar o editor.
- Recrie dispositivos e recursos gráficos quando necessário.
- Não prometa troca instantânea de backend sem suporte real.
- Nunca substitua silenciosamente a API selecionada.
- Exiba a API efetivamente utilizada e as capacidades disponíveis.

## 10. Renderização e qualidade visual

A qualidade gráfica não deve ser medida pela quantidade de opções disponíveis.

Priorize uma imagem coerente, estável e visualmente convincente.

### Base rasterizada

- PBR.
- HDR.
- Iluminação direta e indireta.
- Sombras coerentes.
- Normal maps.
- Roughness.
- Metallic.
- Ambient occlusion.
- Emissivos.
- Transparência.
- Exposição.
- Tone mapping.
- Espaços de cor corretos.
- Antialiasing apropriado.

A renderização sem Ray Tracing também deve possuir qualidade aceitável.

Não utilize Ray Tracing para mascarar uma base rasterizada deficiente.

### Reflexos

Avalie técnicas apropriadas:

- Screen Space Reflections.
- Reflection probes.
- Reflexos planares.
- Ray Traced Reflections.

Cubemaps do céu e brilho especular não constituem prova de reflexos dinâmicos.

Demonstre coerência entre materiais, iluminação, geometria e objetos em movimento.

### Ray Tracing

O Ray Tracing deve utilizar aceleração por hardware quando suportada.

Avalie:

- BLAS e TLAS.
- Reutilização e atualização incremental.
- Geometria estática e dinâmica.
- Skinning.
- Materiais.
- Sombras.
- Reflexos.
- Iluminação indireta.
- Amostragem eficiente.
- Motion vectors.
- Reprojeção.
- Rejeição de histórico.
- Desoclusão.
- Denoising temporal e espacial.

Não considere Ray Tracing pronto para uso quando apresentar ruído excessivo, cintilação, ghosting ou instabilidade durante movimento.

### Path Tracing

- Diferencie Path Tracing progressivo de referência e modo interativo.
- Implemente acumulação coerente.
- Invalide histórico somente quando necessário.
- Preserve estabilidade temporal.
- Avalie técnicas de amostragem apropriadas.
- Utilize denoising adequado.
- Não aumente indiscriminadamente samples por pixel.
- Não esconda problemas com borramento excessivo.
- Não sacrifique desempenho sem medir o benefício visual.

Path Tracing é um recurso progressivo, não um requisito para concluir os primeiros marcos.

## 11. DLSS e reconstrução de imagem

Avalie integração real e compatibilidade de:

- DLSS Super Resolution.
- DLSS Ray Reconstruction.
- DLSS Frame Generation.
- FSR.
- XeSS, quando relevante.

Cada tecnologia representa uma capacidade independente.

- Utilize SDKs legítimos e respeite condições de distribuição.
- Valide a cobertura dos bindings em Vulkan e DirectX 12.
- Detecte recursos por adaptador, driver, backend e SDK.
- Não determine compatibilidade exclusivamente pelo fabricante.
- FSR não é exclusivo de GPUs AMD.
- Não exponha modos não integrados.
- Não confunda detecção com funcionamento.
- Não confunda Super Resolution com Ray Reconstruction.
- Não confunda FPS apresentado com FPS realmente renderizado.
- Não utilize Frame Generation para esconder baixa responsividade.
- Informe combinações válidas e limitações reais.

Quando não houver integração funcional, apresente o recurso como indisponível ou experimental.

## 12. Shaders e gerenciamento gráfico

- Avalie HLSL como linguagem compartilhada de shaders.
- Utilize DXC para gerar DXIL e SPIR-V quando compatível.
- Evite duplicação desnecessária da lógica de iluminação.
- Documente diferenças de binding entre APIs.
- Utilize cache persistente de shaders e pipelines.
- Invalide caches por conteúdo, configuração e versão relevante.
- Compile shaders de forma assíncrona quando possível.
- Evite compilação de pipelines inesperada durante gameplay.
- Não recrie recursos gráficos a cada frame sem necessidade.
- Utilize gerenciamento explícito de recursos e sincronização.
- Avalie render graph quando houver benefício concreto.
- Não implemente um render graph excessivamente genérico antes de existir demanda real.

## 13. Importação e otimização de assets

Assets de qualidade não significam necessariamente geometria excessiva.

Preserve os arquivos originais e gere representações apropriadas para execução em tempo real.

### Importação

- Priorize glTF e GLB.
- Preserve materiais PBR.
- Preserve animações, skeletons e skinning.
- Respeite unidades, escalas e orientações.
- Utilize importação assíncrona quando possível.
- Exiba progresso, erros e cancelamento.
- Não bloqueie o editor ao importar modelos complexos.
- Cacheie resultados por conteúdo e configurações.

### Diagnóstico de modelos

Exiba informações relevantes:

- Quantidade de vértices.
- Quantidade de triângulos.
- Quantidade de submeshes.
- Quantidade de materiais.
- Quantidade de bones.
- Resolução das texturas.
- Estimativa de memória.
- LODs disponíveis.
- Complexidade dos colisores.
- Custo potencial em Ray Tracing.

Modelos inadequados para gameplay devem gerar avisos informativos.

Não rejeite automaticamente modelos complexos quando houver utilização legítima.

### Otimização

Avalie e implemente progressivamente:

- LOD automático.
- Simplificação de malhas.
- Mesh optimization.
- Instancing.
- Frustum culling.
- Occlusion culling.
- Mipmaps.
- Compressão de texturas.
- Streaming de assets.
- Reutilização de materiais.
- Redução de draw calls.
- Otimização de skinning.
- Colisores simplificados.
- Geometria alternativa para Ray Tracing.
- Atualização eficiente de estruturas de aceleração.

Não altere destrutivamente o modelo original.

Não use low poly como direção artística obrigatória.

Preserve detalhes através de materiais e normal maps quando apropriado.

Não anuncie geometria virtualizada ou tecnologia equivalente ao Nanite sem implementação real.

### Fontes de assets

Considere:

- Poly Haven.
- ambientCG.
- Sketchfab.
- Khronos Sample Assets.
- Kenney, quando adequado à direção artística.
- Mixamo, conforme condições de utilização.
- Assets próprios.
- Modelos procedurais produzidos localmente.

Verifique licenças, atribuições e direitos de redistribuição individualmente.

Não dependa de Meshy ou serviços pagos sem autorização.

## 14. Física

A física deve priorizar estabilidade, previsibilidade e interação ambiental.

Avalie bibliotecas especializadas sem impor uma implementação específica antes do planejamento.

### Requisitos progressivos

- Timestep fixo.
- Interpolação visual.
- Corpos estáticos, cinemáticos e dinâmicos.
- Colisores.
- Sensores.
- Constraints.
- Juntas.
- Gravidade.
- Atrito.
- Restituição.
- Massa.
- Inércia.
- Amortecimento.
- Forças.
- Impulsos.
- CCD.
- Raycasts.
- Sweeps.
- Overlap queries.
- Camadas e filtros de colisão.
- Sleeping e ativação.

Utilize 60 Hz como referência inicial de simulação, sujeita a medição e ajuste.

Não vincule a simulação ao FPS apresentado.

### Ciclo de vida

- Remova ou desative recursos físicos quando uma entidade for destruída.
- Não deixe colisores invisíveis ou corpos órfãos.
- Respawn deve restaurar recursos exatamente uma vez.
- Destruição de entidades deve respeitar referências, constraints e callbacks.
- Troca de cena deve liberar recursos corretamente.
- Stop deve descartar os recursos temporários da simulação.

## 15. Gameplay e interação ambiental

Utilize Control como referência de experiência física.

Priorize mecanismos reutilizáveis:

- Telecinese.
- Levitação.
- Manipulação de objetos.
- Arremesso.
- Impactos.
- Portas articuladas.
- Objetos interativos.
- Destruição.
- Fragmentação.
- Colisão entre objetos.
- Reação física a disparos.
- Movimentação de personagens.
- Câmeras em primeira e terceira pessoa.
- Animações.
- Feedback visual e sonoro.

Não implemente toda essa lista simultaneamente.

Não introduza código específico de um jogo no núcleo da engine.

### Destruição

- Utilize fragmentação controlada quando apropriado.
- Preserve coerência visual e física.
- Defina limites de detritos.
- Reutilize recursos.
- Descarte objetos sem relevância de forma controlada.
- Não simule milhares de fragmentos permanentemente sem necessidade.
- Diferencie destruição visual, física, estrutural e volumétrica.
- Não anuncie uma técnica que não foi implementada.

### Personagens

- Movimentação responsiva.
- Colisão consistente.
- Rampas e degraus.
- Salto.
- Detecção de chão.
- Câmera com tratamento de obstáculos.
- Animação coerente com movimentação.
- Interações baseadas em alcance e colisão.
- Configurações reutilizáveis.
- Suporte progressivo a IK e ragdoll.

## 16. Terreno

O terreno deve ser uma ferramenta realmente utilizável, não apenas uma malha editável.

### Ferramentas

- Elevar.
- Rebaixar.
- Suavizar.
- Nivelar.
- Pintar materiais.
- Definir raio.
- Definir força.
- Definir falloff.
- Exibir prévia do pincel.
- Undo e redo.

Cada gesto de edição deve constituir uma operação coerente.

- Utilize atualização incremental por setores.
- Não regenere o terreno inteiro a cada alteração.
- Preserve continuidade entre setores.
- Atualize renderização, física e navegação de forma consistente.
- Mantenha consultas espaciais coerentes com a geometria visível.

Aberturas, cavernas e geometria volumétrica exigem suporte real.

Não anuncie escultura volumétrica quando houver somente heightmaps.

## 17. Vegetação e ambiente

Utilize Far Cry 5 como referência de densidade, variedade e naturalidade.

Avalie:

- Distribuição procedural.
- Pintura manual.
- Espécies configuráveis.
- Densidade.
- Variações de escala e rotação.
- Máscaras de distribuição.
- Instancing.
- LODs.
- Culling.
- Billboards quando apropriado.
- Vento.
- Sombras.
- Interação física seletiva.

### Distribuição

- Valide a superfície realmente atingida.
- Considere inclinação, apoio, espaço e obstruções.
- Não plante através de paredes, pisos ou tetos.
- Diferencie superfícies sobrepostas.
- Não utilize somente a altura Y para determinar validade.
- Revalide incrementalmente setores afetados.
- Não transfira automaticamente vegetação para outro andar.
- Preserve distribuição durante undo e redo.

### Desempenho

- Não crie uma entidade persistente completa para cada tufo de grama.
- Compartilhe malhas e materiais.
- Agrupe instâncias por espécie e setor.
- Utilize distância de renderização configurável.
- Evite atualizar vegetação distante sem necessidade.
- Não reconstrua toda a floresta durante uma edição localizada.

### Vento

- Utilize configuração ambiental reutilizável.
- Permita alteração durante gameplay.
- Preserve coerência entre geometria, sombras e reflexos quando suportado.
- Utilize o relógio de simulação.
- Não duplique atualizações de vento entre viewports.

## 18. Desempenho e estabilidade

Desempenho é um requisito arquitetural, não uma etapa exclusivamente final.

### Métricas

Quando disponíveis, monitore:

- FPS renderizado.
- FPS apresentado.
- Frame time.
- Tempo de CPU.
- Tempo de GPU.
- Percentis de frame time.
- Picos de latência.
- Draw calls.
- Triângulos processados.
- RAM.
- VRAM.
- Carregamento de assets.
- Compilação de shaders.
- Atualização de estruturas RT.
- Custo dos passes gráficos.
- Tempo de física.
- Tempo de inicialização.

Não invente métricas.

Não utilize somente FPS médio para avaliar fluidez.

### Otimização

- Meça antes de otimizar.
- Investigue a causa real de engasgos.
- Preserve caches.
- Evite alocações repetitivas.
- Utilize armazenamento contíguo quando apropriado.
- Reutilize buffers e recursos.
- Evite sincronizações desnecessárias.
- Evite bloqueios da thread principal.
- Utilize paralelismo quando houver benefício medido.
- Não introduza complexidade apenas por performance teórica.
- Não remova Option<T> ou Some por pressupostos de desempenho.

### Hardware de referência

Considere como ambiente inicial:

- Intel Core i7-13700H.
- NVIDIA RTX 4050 Laptop GPU.
- 6 GB de VRAM.
- 32 GB de RAM.
- Windows.

Utilize esse hardware como referência de desenvolvimento, não como garantia universal.

Avalie Linux progressivamente através do backend Vulkan.

Não amplie plataformas sem necessidade concreta.

## 19. Leveza e distribuição

A TDark deve buscar footprint reduzido sem sacrificar qualidade.

- Meça separadamente editor, runtime, bibliotecas e conteúdo.
- Não utilize tamanho de arquivo como única métrica de eficiência.
- Não inclua ferramentas editoriais no jogo exportado.
- Não distribua caches de compilação.
- Não distribua SDKs completos quando somente bibliotecas específicas forem necessárias.
- Não inclua assets não utilizados sem justificativa.
- Avalie linking estático e dinâmico conforme tamanho, licenciamento e manutenção.
- Preserve licenças e avisos obrigatórios.
- Utilize compressão quando apropriado.
- Não aplique minificação destrutiva ao código.
- Não degrade assets exclusivamente para atingir um tamanho arbitrário.

Metas de tamanho e desempenho devem ser definidas com baselines reais.

## 20. Projeto demonstrativo

A primeira demonstração deve comprovar a qualidade e a utilidade da engine.

Direção artística preferencial:

Uma instalação de pesquisa brutalista cercada por vegetação, com corredores, escritórios, concreto, vidro, metal e iluminação atmosférica.

Referências de experiência:

- Control.
- Far Cry 5.
- Mansion Escape, quando autorizado como referência.

### Desenvolvimento progressivo

Comece com:

1. Uma sala visualmente convincente.
2. Materiais PBR de qualidade.
3. Iluminação coerente.
4. Reflexos estáveis.
5. Objetos manipuláveis.
6. Personagem controlável.
7. Interações físicas.

Expanda posteriormente para:

- Telecinese.
- Combate.
- Destruição.
- Corredores.
- Ambientes externos.
- Terreno.
- Vegetação.
- Inimigos.
- Animações.

Não utilize uma arena genérica de primitivas como demonstração definitiva de qualidade visual.

Primitivas são permitidas em testes técnicos.

Não introduza assets excessivamente complexos sem diagnóstico e otimização.

## 21. Critérios de qualidade e aceite

Classifique funcionalidades como:

- Experimental: prova de conceito.
- Funcional: fluxo básico implementado.
- Validado: critérios observados em condições documentadas.
- Pronto para uso: qualidade, estabilidade e desempenho aceitáveis no escopo acordado.

Compilar não significa validar.

Detectar um SDK não significa integrá-lo.

Exibir um controle não significa implementar seu comportamento.

### Renderização

Considere:

- Cena parada.
- Câmera em movimento.
- Objetos dinâmicos.
- Materiais diferentes.
- Bordas.
- Desoclusão.
- Reflexos.
- Ruído.
- Ghosting.
- Cintilação.
- Frame time.
- Resolução.
- Backend efetivo.

### Física

Considere:

- Instanciação.
- Contato.
- Interação.
- Remoção.
- Respawn.
- Repetição.
- Troca de cena.

### Editor

Considere:

- Interação.
- Feedback.
- Persistência.
- Undo e redo.
- Responsividade.
- Erros.
- Consistência.
- Precisão dos controles.

Não marque funcionalidades como prontas quando existirem limitações relevantes não resolvidas.

## 22. Compilação e validação

- Preserve compilação incremental.
- Preserve Cargo.lock quando existir.
- Nunca execute cargo clean sem autorização explícita.
- Agrupe alterações coerentes antes de compilar.
- Não execute builds completos depois de cada modificação.
- Prefira validações direcionadas ao subsistema alterado.
- Execute builds release somente quando necessários.
- Não repita comandos sem uma nova hipótese ou alteração relevante.
- Não baixe SDKs, modelos gigantes ou dependências pesadas sem necessidade concreta.

Testes e validações devem fazer parte do escopo aprovado.

Não execute suítes completas por conveniência.

Não substitua testes relevantes por simples verificações de sintaxe.

### Limite de iterações

Utilize como padrão até três ciclos de compilação ou execução para investigar a mesma hipótese.

Esse limite não é uma obrigação de executar três vezes.

Ao atingir o limite:

- Informe o diagnóstico.
- Informe as evidências.
- Informe o que permanece pendente.
- Solicite autorização antes de continuar ciclos extensos.

Não execute loops indefinidos de tentativa e erro.

## 23. Capturas e validação visual

- Utilize capturas somente quando necessárias para avaliar um requisito visual.
- Prefira uma comparação representativa.
- Não capture a interface depois de cada alteração.
- Não gere dezenas de imagens para comprovar uma única funcionalidade.
- Não repita capturas sem mudança relevante.
- Reutilize evidências existentes.
- Utilize métricas, logs e testes direcionados quando forem suficientes.
- Não invente screenshots ou resultados.
- Diferencie observação visual de benchmark controlado.

Capturas não substituem validação de interação, estabilidade ou desempenho.

## 24. Economia de contexto e utilização de ferramentas

Considere eficiência de contexto uma obrigação de desenvolvimento.

- Leia somente arquivos relevantes à tarefa.
- Utilize buscas direcionadas.
- Prefira rg para localizar implementações.
- Leia trechos específicos de arquivos grandes.
- Evite reler código inalterado.
- Não leia Cargo.lock integralmente.
- Não enumere caches, builds, target ou dist sem necessidade.
- Não leia dependências vendorizadas integralmente.
- Inspecione implementações externas somente quando necessário.
- Comece pela parte relevante dos logs.
- Limite saídas excessivas de ferramentas.
- Não crie scripts descartáveis sem benefício concreto.
- Não regenere assets inalterados.
- Não execute subagentes sem necessidade clara.
- Não utilize paralelismo de agentes indiscriminadamente.
- Não faça investigações amplas quando uma busca localizada for suficiente.

Quando o contexto ficar grande:

- Preserve um resumo das decisões.
- Registre arquivos alterados.
- Registre hipóteses investigadas.
- Registre validações realizadas.
- Registre bloqueios.
- Preserve o próximo passo.
- Compacte o contexto quando apropriado.

Não afirme conhecer a franquia restante quando essa informação não estiver disponível.

## 25. Documentação

Mantenha documentação proporcional à complexidade.

Estrutura sugerida:

- docs/PLAN.md
- docs/STATUS.md
- docs/ARCHITECTURE.md
- docs/GUIA.md
- docs/decisions/
- docs/specs/

Crie documentos somente quando necessários.

Especificações detalhadas devem permanecer separadas destas instruções.

Leia apenas as especificações relevantes à tarefa atual.

Documente:

- Decisões arquiteturais.
- Contratos públicos.
- Limitações conhecidas.
- Convenções.
- Dependências.
- Processo de build.
- Processo de distribuição.
- Criação de objetos.
- Criação de componentes.
- Desenvolvimento de gameplay.
- Extensão dos subsistemas.

A documentação deve permitir que o proprietário continue desenvolvendo a engine sem depender permanentemente de uma IA.

Não transforme documentação em repetição extensa do histórico de implementação.

## 26. Git e independência das implementações

- Trabalhe exclusivamente na branch claude.
- Preserve a implementação existente na branch codex.
- Preserve development conforme organização do repositório.
- Não misture implementações sem autorização.
- A versão Codex pode ser consultada como referência técnica.
- Não herde automaticamente arquitetura, dependências ou decisões da versão Codex.
- Não altere outras branches.
- Não faça merge automaticamente.
- Não crie PR sem solicitação.
- Não execute push sem autorização.
- Não reverta trabalho do usuário.
- Não utilize operações destrutivas sem autorização.
- Preserve alterações locais existentes.

A implementação Claude deve ser avaliada por seus próprios critérios técnicos, não pela quantidade de código produzido em comparação com Codex.

## 27. Legibilidade e manutenção

- Utilize código idiomático.
- Preserve organização clara.
- Evite arquivos e funções monolíticos.
- Evite duplicação.
- Não introduza abstrações especulativas.
- Não comprima declarações para reduzir artificialmente tamanho de código.
- Documente invariantes e decisões não óbvias.
- Utilize comentários úteis.
- Mantenha contratos explícitos.
- Utilize unsafe somente quando necessário e justificado.
- Encapsule interoperabilidade e operações inseguras.
- Não esconda falhas atrás de fallbacks silenciosos.
- Não sacrifique manutenção por benchmarks irrelevantes.

O código deve ser compreensível por um desenvolvedor humano.

## 28. Ordem inicial de implementação

Não inicie automaticamente todos os marcos.

### Marco 0 — Planejamento

- Avaliar tecnologias.
- Validar compatibilidade de SDKs.
- Definir arquitetura.
- Definir contratos.
- Avaliar design do editor.
- Identificar riscos.
- Registrar decisões.

### Marco 1 — Prova gráfica

- Janela nativa.
- Inicialização Vulkan.
- Inicialização DirectX 12.
- Cena simples compartilhada.
- Shaders compartilhados quando compatíveis.
- Gerenciamento básico de recursos.
- Verificação de capacidades.
- Medições iniciais.

### Marco 2 — Qualidade rasterizada

- PBR.
- Materiais.
- Iluminação.
- Sombras.
- HDR.
- Exposição.
- Reflexos rasterizados.
- Importação de modelos.

### Marco 3 — Ray Tracing

- Estruturas de aceleração.
- Reflexos.
- Sombras.
- Denoising.
- Estabilidade temporal.
- Validação nos dois backends.

### Marco 4 — Reconstrução de imagem

- DLSS Super Resolution.
- Avaliação de Ray Reconstruction.
- Avaliação de Frame Generation.
- FSR conforme compatibilidade.
- Métricas reais.

### Marco 5 — Runtime

- Entidades.
- Componentes.
- Cenas.
- Prefabs.
- Assets.
- Scripting.
- Física.
- Ciclo de vida.

### Marco 6 — Editor

- Implementar o design aprovado.
- Hierarquia.
- Inspector.
- Biblioteca.
- Gizmos.
- Play Mode.
- Console.
- Persistência.

### Marco 7 — Interatividade

- Personagens.
- Telecinese.
- Manipulação física.
- Arremesso.
- Impactos.
- Destruição controlada.

### Marco 8 — Ambiente

- Terreno.
- Vegetação.
- Vento.
- Otimização de ambientes.
- Demonstração interna e externa.

### Marco 9 — Refinamento

- Profiler.
- Otimização.
- Estabilidade.
- Distribuição.
- Documentação.
- Qualidade de produção.

A ordem pode ser ajustada mediante justificativa e aprovação.

Não avance automaticamente para o próximo marco.

## 29. Encerramento de tarefas

Ao concluir uma tarefa, informe de forma objetiva:

- O que foi implementado.
- O que foi alterado.
- O que foi validado.
- O que não foi validado.
- Limitações restantes.
- Bloqueios relevantes.
- Próximo passo recomendado.

Não apresente funcionalidades planejadas como concluídas.

Não prometa qualidade ou desempenho sem evidência.

Não continue procurando melhorias indefinidamente após cumprir a tarefa.

## 30. Filosofia

Quality first.
Performance always.
Features when justified.

A TDark Engine não deve competir pela quantidade de funcionalidades.

Deve buscar identidade própria através de:

- Independência arquitetural.
- Qualidade gráfica.
- Interatividade física.
- Fluidez.
- Leveza.
- Produtividade.
- Manutenção humana.

Uma implementação pequena, sólida e extensível é preferível a uma engine gigantesca composta por funcionalidades superficiais.

O objetivo não é produzir a maior quantidade possível de código.

O objetivo é construir uma ferramenta que seja genuinamente útil.

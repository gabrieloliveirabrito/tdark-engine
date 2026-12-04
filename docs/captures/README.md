# Registro visual da implementação

Capturas reais do framebuffer Vulkan no Windows, feitas pelo próprio aplicativo. A última sequência usa o build **Release** e inclui o viewport 3D e a interface. Nenhuma imagem foi gerada por IA.

| Captura | O que mostra |
| --- | --- |
| [Cena inicial](01-sandbox-inicial.png) | Terreno de 1 m, jogador, primitivas e iluminação padrão |
| [Inspetor e gizmos](02-inspector-primitivas.png) | Seleção, tamanho em metros, colisor e propriedades de material |
| [Amanhecer](03-amanhecer.png) | Prévia às 06:00 com controles de Environment |
| [Noite](04-noite.png) | Mesmo cenário à meia-noite |
| [Play](05-play-processo-separado.png) | Runtime em processo separado apresentado no viewport |
| [Pausa e métricas](06-play-pausado-metricas.png) | Pausa e telemetria real do filho |
| [Navmesh e rotas](07-navmesh-rotas.png) | Polígonos navegáveis em azul, limites dos blocos em laranja e rotas em vermelho |
| [Passos e superfícies](08-passos-superficies.png) | Emissor no Living e pisos com materiais de contato distintos |
| [Jogo exportado](runtime-export.png) | Runtime aberto sem argumentos de projeto/cena, lendo o projeto e a cena de conteúdo da pasta exportada |

![Editor com cena e inspetor](02-inspector-primitivas.png)

O [relatório do tour](tour-report.json) registra PIDs distintos, posição do jogador, memória, intervalos de quadro e 2.232 polígonos navegáveis neste cenário. A amostra mistura edição e Play e não deve ser interpretada como benchmark controlado de FPS apresentado ou GPU. As oito capturas numeradas incluem a navegação poligonal, a interpolação e os novos pisos. `runtime-export.png` preserva a validação de exportação de uma iteração anterior.

[audio-events.json](audio-events.json) registra eventos do runtime Release atravessando os pisos de madeira, metal e pedra, com seis WAVs distintos decodificados e hashes dos arquivos. É evidência da seleção e transporte dos sons; a revisão auditiva permanece pendente.

As pastas [iteration-01](iteration-01), [iteration-02](iteration-02), [iteration-03](iteration-03), [iteration-04](iteration-04) e [iteration-05](iteration-05) preservam o progresso. A segunda registra uma falha de composição HDR; a terceira registra a correção antes do ajuste de sincronização entre a mudança de horário e a captura. A quarta preserva a sequência anterior à navmesh; a quinta, anterior aos novos pisos. As imagens na raiz são a sequência mais recente revisada.

Durante a conferência por automação nativa, o Windows foi bloqueado. A revisão final das imagens internas pôde continuar; a conferência interativa de teclado, mouse e áudio permanece pendente. A imagem da tela de bloqueio foi descartada.

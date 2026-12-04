# Patch de dependência

`bevy_render` é a versão 0.20.1 distribuída pelo Bevy, copiada do pacote Cargo.
Sua licença continua MIT OR Apache-2.0 e a autoria continua do projeto Bevy.
Origem: https://github.com/bevyengine/bevy/tree/v0.20.1/crates/bevy_render

Alteração local: em `src/renderer/raw_vulkan_init.rs`, respeitar a máscara de
backends antes de criar uma instância Vulkan manual. Sem esse desvio, habilitar
os hooks Vulkan usados pelo DLSS fazia uma solicitação explícita de DirectX 12
inicializar Vulkan. A alteração preserva os hooks quando Vulkan é solicitado.

Não leia esta pasta inteira para obter contexto. O código da engine fica em
`crates`; o único trecho modificado está documentado acima. Remova o patch quando
a dependência upstream corrigir esse comportamento e os dois caminhos forem
verificados novamente.

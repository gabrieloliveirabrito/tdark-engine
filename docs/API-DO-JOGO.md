# Acessar objetos e chamar comportamentos

Prefabs e ligações de modelos a ossos estão explicados em
[Prefabs e personagens](PREFABS-E-PERSONAGENS.md). O componente `BoneSocket`
faz parte da API tipada de componentes; seu `rig` referencia o objeto que
contém o modelo animado e `bone` escolhe o socket, como `WeaponR`.

Cada objeto tem um ID persistente. Você usa esse ID para buscar componentes
sem depender do texto do nome na hierarquia. Os exemplos usam a API nova; sua
compilação e integração estão sendo verificadas neste lote.

```rust
use tdark_core::scene::Living;

// Busca a vida no próprio objeto.
if let Some(living) = scene.component_mut::<Living>(object_id) {
    living.health = 100.;
}

// Um componente filho, como a arma, pode acessar o Living de um ancestral.
scene.invoke_parent::<Living, _>(weapon_id, |living| {
    living.health = (living.health - 10.).max(0.);
});
```

`invoke` chama uma operação no componente do objeto. `invoke_parent` procura
primeiro no pai e sobe a hierarquia. Se não encontrar o tipo, retorna `None`.
A busca tem limite para não ficar presa caso um arquivo contenha um ciclo de pais.
Dentro da função recebida, você pode chamar os métodos públicos daquele componente.

Para classes próprias do jogo, implemente `GameClass::read` e `write`. A primeira
constrói o tipo Rust a partir dos dados da cena; a segunda guarda as alterações.
O sandbox já fornece essa adaptação para Monster.

```rust
scene.invoke_class::<Monster, _>(enemy_id, |monster, scene| {
    monster.think(enemy_id, player_id, scene, physics);
});
```

Há também `invoke_parent_class` para procurar a classe nos ancestrais. Esses
acessos são tipados: chamar uma função de um tipo errado não é tratado como uma
chamada de texto com sucesso fictício. Ainda não há um sistema visual completo
de eventos e conexões de métodos no inspetor.

Os scripts ficam no projeto do jogo. O editor carrega o módulo compilado por uma
interface C versionada, trocando dados de cena e comandos em JSON. Nenhum objeto
Rust ou alocação muda de dono entre o editor e a biblioteca, o que evita depender
da compatibilidade de memória de tipos Rust entre builds diferentes.

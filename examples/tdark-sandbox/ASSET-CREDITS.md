# Assets do FPS

## Terreno e vegetação

- **Grass pack (lowpoly, game-ready)**, por **LOLIPOP**.
  [Original](https://sketchfab.com/3d-models/grass-pack-lowpoly-game-ready-422f42f618d342c6958b02613dc57403),
  [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
  As 15 variantes preservam a geometria original. Pivôs foram centralizados na
  base e os materiais PBR reconstruídos. COLOR_0 guarda AO em cinza;
  TEXCOORD_1 guarda o peso original de vento. A autoria e os hashes estão em
  `Assets/Models/Vegetation/GrassPack/provenance.json`.
- **Aerial Grass Rock**, **Brown Mud Leaves 01** e **Rock Boulder Dry**, da
  [Poly Haven](https://polyhaven.com/license), CC0. As texturas 2K originais ficam
  em `Assets/Textures/Terrain`, com procedência e hashes por material.
  Os mapas por setor usados pela engine são derivados em memória.
- A malha da caverna da demonstração é criada pelo script do próprio projeto,
  sob a licença MIT/Apache-2.0 do código. Ela não pertence ao pacote externo.

- **M4 - FPS Weapon Animations Pack (v.1)**, por **BarcodeGames**.
  [Modelo original](https://sketchfab.com/3d-models/m4-fps-weapon-animations-pack-v1-662fc74dda2646cfb48fc610705768ef),
  [autor](https://sketchfab.com/barcodegames),
  [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
  O FBX foi convertido para GLB com braços, arma, texturas e animações originais.
  A origem foi alinhada à câmera; peças rígidas receberam vínculo aos seus ossos.
  As recargas normal e vazia mantêm as durações exportadas. A geometria não foi
  simplificada. Arquivos e hashes: `Assets/Models/Weapons/M4Fps/provenance.json`.

- **Modern Tactical Soldier**, por **ItsKrish7**.
  [Modelo original](https://sketchfab.com/3d-models/modern-tactical-soldier-ab88f581b1ba46f2a0bd33de06040533),
  [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
  O original é uma malha estática sem esqueleto ou animações. A versão do FPS
  mantém a geometria e as texturas PBR, normaliza a altura para 1,82 m e a frente
  para +Z, recebe esqueleto ajustado e pesos transferidos do humanoide já presente
  no projeto. As animações de rifle vêm desse humanoide e foram adaptadas; elas
  não pertencem ao pacote do Sketchfab. Consulte também as condições de dados
  MakeHuman e movimentos CMU em `Assets/Models/Characters/Soldier/LICENSE.txt`.
  Arquivos, hashes e relatório: `Assets/Models/Characters/TacticalSoldier/`.

O M4A1 CC0 anterior continua sendo a arma de mundo conectada ao socket `WeaponR`
do inimigo. As demais licenças e fontes continuam em `assets-index.json` e nos
diretórios de cada asset. Os modelos externos não são relicenciados pela licença
MIT/Apache-2.0 do código da engine.

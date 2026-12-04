# Assets da demonstração

`step.wav` foi sintetizado localmente com ruído determinístico e um oscilador de 95 Hz, em mono, PCM 16 bits / 22050 Hz. Está sob a mesma licença dupla do projeto. Não contém gravação de pessoa nem material de terceiros.

As seis variantes `step-{stone,wood,metal}-{1,2}.wav` também são originais e sintetizadas. `python scripts/generate_demo_audio.py` as reproduz com sementes fixas, envelopes sem corte e timbres diferentes. O piso de madeira e o de metal na demonstração selecionam suas variantes pelo `Collider.surface`. O terreno usa pedra; superfícies desconhecidas usam a lista padrão do emissor. Isso comprova seleção e reprodução de arquivos distintos, não realismo acústico.

As seis primitivas são geradas em Rust, sem arquivos de mesh.

`kenney/walk-adventurer.glb` é uma amostra CC0 do pacote [Animated Characters Protagonists](https://kenney.nl/assets/animated-characters-protagonists). Inclui 45 joints e os clipes Targeting Pose e Walk. A única alteração foi atribuir a textura `adventurer.png` fornecida no mesmo pacote ao material. `kenney/License.txt` preserva a licença original e `kenney/provenance.json` registra origem, alterações e hashes. Para reproduzir a preparação e a cena de validação a partir do ZIP oficial: `python scripts/prepare_humanoid_fixture.py caminho/do/pacote.zip`. A cena `Scenes/humanoid.json` mantém o controlador separado do rig visual.

`flight-helmet/` contém o modelo PBR original CC0 do Khronos, usado nos alvos
e na comparação de reflexos. `polyhaven/bolt_action_rifle_7_62/` e
`polyhaven/ammo_box/` contêm modelos CC0 da Poly Haven com texturas PBR 2K.
Todos preservam a geometria e as texturas originais; cada pasta guarda licença,
origem e hashes em `provenance.json`. O índice na raiz do projeto distingue
arquivos incluídos de referências externas. Esses modelos não foram criados
especificamente para RT; a engine prepara suas malhas para o renderer atual.

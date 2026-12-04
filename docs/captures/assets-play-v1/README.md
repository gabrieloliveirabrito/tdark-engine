# Assets e Play no editor

`01-manual.png` é uma captura real pelo atalho F9. Mostra o Play executando no
editor, a Biblioteca com arquivos reais de `Assets/flight-helmet`, menu de criação
de primitivas e Transform acima da classe no inspetor.

O primeiro build do módulo Rust concluiu em 58,28 segundos, sem Bevy/renderer.
O editor carregou `tdark_sandbox.dll` e executou o comportamento do sandbox.
Foram observados dois ciclos de Jogar/Parar pela janela nativa. O módulo continuou
com 3.260.416 bytes e timestamp UTC 2026-12-04 03:25:05; o log manteve 1.648 bytes e
o mesmo timestamp. Não houve recompilação nesses ciclos de Play.

Navegar pela Biblioteca funcionou. O arraste ainda falhou nesta iteração e está
sendo corrigido. Não foi executada suíte de testes Rust. A imagem não comprova
reflexos fora da câmera, DirectX ou Frame Generation.

O comando Arquivo → Salvar cena reduziu o sandbox de 37.108 para 20.524 bytes,
mantendo os mesmos dados ao normalizar componentes ausentes e terreno plano.
A lista de alturas passou a ser omitida e 190 campos `null` foram eliminados.
Quatro opções aninhadas ainda eram serializadas como `null` nessa captura;
o lote seguinte estende a omissão para as opções dos componentes internos.

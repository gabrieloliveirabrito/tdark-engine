# DLSS Ray Reconstruction

O RT Realtime do Solari produz amostras ruidosas. Ray Reconstruction é a etapa
DLSS que reconstrói essa iluminação; habilitar DLSS Super Resolution sozinho
não equivale a habilitar esse denoiser. O Path Tracer de referência mantém um
caminho separado de acumulação, adequado para comparar imagens paradas.

A integração nova usa a feature opcional `dlss-rr` do desktop. A preparação
Windows guarda SDK, cabeçalhos e ferramentas somente em `target`, ignorado
pelo Git. Não instala ferramentas globalmente:

```powershell
python scripts/setup_dlss_rr.py
```

O script imprime as variáveis da sessão e o comando de build. SDK NVIDIA
v310.9.1, cabeçalhos Vulkan v1.4.321 e libclang 18.1.1 são fixados. Os arquivos
NVIDIA são conferidos pelos hashes de blobs Git e recebem registro SHA256.
O SDK tem licença própria; não é parte da licença MIT/Apache da engine.

No Vulkan, Bevy controla DLSS SR/RR. No DirectX 12, a integração FrameGen
controla DLSS. Manter os dois inicializadores NGX ativos no mesmo processo
causou falhas de finalização, por isso cada backend tem um único proprietário.
O caminho Solari atual continua sem RT em DirectX; mudar API exige reinício.

O painel de desempenho distingue configuração solicitada de passes DLSS
medidos por timestamps da GPU. Ausência de uma medida não é convertida numa
estimativa de uso da GPU. VRAM total do processo permanece indisponível.

O protocolo de reflexos ganhou uma imagem adicional com Ray Reconstruction,
quando suportado, para compará-la ao RT bruto e ao Path Tracing de referência.
A série `captures/reflections-rr-v4` concluiu com código zero: reflexos presentes,
redução visual do ruído e passe RR medido em aproximadamente 5,80 ms na amostra
GPU. O controle negativo removeu os objetos do reflexo. Movimento e a cena FPS
ainda precisam de revisão; não se trata de benchmark geral de desempenho.

Para distribuição, DLLs e avisos NVIDIA devem acompanhar o executável conforme
a documentação do SDK. O pacote Release antigo ainda não inclui esta integração.

# 11. Critérios de aceite e evidência

- Classifique o estado de cada recurso: experimental (protótipo), funcional (fluxo básico implementado), validado (critérios observados em condições documentadas) ou pronto para uso (fluxos relevantes, erros, desempenho e limitações aceitáveis no escopo definido).
- Defina critérios de aceite por tarefa antes da implementação. Não marque um recurso como validado apenas porque compila ou é detectado pelo SDK.
- Para renderização, considere cena parada e em movimento, objetos dinâmicos, bordas/desoclusão, materiais, backend, resolução e configuração. Para física, considere criação, interação, remoção e repetição. Para editor, considere interação, persistência, undo/redo e feedback.
- Não declare metas numéricas arbitrárias como garantias; estabeleça baseline comparável, condições de teste e objetivo aprovado. Diferencie medições reais de estimativas.
- Não faça novas capturas de tela sem novo pedido explícito do usuário. Reutilize evidências existentes; não abra nem analise imagens sem necessidade da tarefa. Se o aceite visual depender de uma captura não autorizada, registre essa validação como pendente.
- Métricas indisponíveis aparecem como indisponíveis, nunca simuladas. Não declare suporte a RT/DLSS/Frame Generation sem integração e teste reais; diferencie disponibilidade detectada de execução validada.
- Atualize `docs/STATUS.md` de forma concisa: mudança, estado, evidência, limitações e próximos passos. Não repita o histórico inteiro a cada turno.

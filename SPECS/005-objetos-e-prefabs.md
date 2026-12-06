# 5. Objetos programáveis, componentes e prefabs

- Use SceneType e metadados gerados em compilação como base para um registro de tipos. Descubra classes explicitamente registradas/exportadas pelo módulo de gameplay; não dependa de varredura irrestrita ou reflection a cada frame.
- O registro deve associar identidade estável do tipo, nome amigável, categoria, componentes, campos editáveis, valores padrão e fábrica de instância. Separe identidade serializável de nomes internos que podem mudar em refatorações.
- Classes programáveis registradas devem poder aparecer na aba Objetos, mesmo sem prefab previamente criado. Instanciar uma classe deve criar seus componentes declarados com defaults válidos; exigir seleção de assets obrigatórios quando não houver default seguro.
- Prefabs são configurações reutilizáveis de objetos e hierarquias, com referências a assets e overrides. Assets são recursos; não confundir arquivo de malha com entidade de gameplay.
- Preserve acesso tipado aos componentes, composição, referências por ID e API de gameplay simples. Evite reflection por frame, alocações repetitivas e buscas globais desnecessárias.
- Defina comportamento para renomeação, remoção de tipos, campos desconhecidos e recarga de módulos. Não descarte dados silenciosamente. Não declare hot reload de estado privado validado se ainda não existir.
- Componentes de física, renderização, áudio e scripts devem ter ciclo de vida coerente em instanciação, desativação, destruição, respawn, troca de cena e Stop.

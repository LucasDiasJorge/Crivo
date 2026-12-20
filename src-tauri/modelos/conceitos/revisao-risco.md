# Revisão orientada a risco

Fonte: prática de code review

- Leia primeiro o que pode causar dano: perda ou corrupção de dados, segurança e permissão, dinheiro, concorrência, migrações.
- Em cada entrada nova, pergunte: e se vier vazio, nulo, enorme, duplicado, fora de ordem, ao mesmo tempo?
- Confira o caminho de erro tanto quanto o caminho feliz: o que acontece quando a chamada externa falha ou demora?
- Mudança de contrato (API, banco, formato de arquivo) quebra quem já usa? Há compatibilidade?
- Achado sem cenário concreto de falha não entra.

# Quando o outro lado falha

Fonte: Martin Kleppmann, Designing Data-Intensive Applications; Sam Newman, Building Microservices

- Toda chamada externa tem tempo limite. Dependência lenta derruba mais do que dependência fora do ar.
- Tempo esgotado é resultado desconhecido, não falha: o outro lado pode ter feito. Consulte antes de reenviar ou use um identificador da operação que torne a repetição segura.
- Repita só erro passageiro, com limite de tentativas e intervalo crescente e variado, em uma camada só.
- Gravar no banco e avisar outro sistema são duas escritas: uma pode falhar sem a outra. Diga o que acontece nesse meio.
- Quem recebe mensagem vai recebê-la repetida e fora de ordem.
- Para cada dependência, responda: o que a pessoa vê quando ela está fora?

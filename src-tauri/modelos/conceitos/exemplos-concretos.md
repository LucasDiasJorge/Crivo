# Requisito por exemplos

Fonte: Eric Evans, Domain-Driven Design; Sam Newman, Building Microservices

- Troque a frase vaga por um exemplo com valores: não "calcula o frete", e sim "pedido de R$ 199,90 paga R$ 15; de R$ 200,00, nada".
- Regra com duas ou mais condições: passe por todas as combinações. A que ninguém citou é uma pergunta.
- Adjetivo não é requisito. "Rápido" vira tempo, volume e percentil: "95% das buscas em até 300 ms, com 10 mil itens".
- Todo caminho de erro pede uma decisão: o que a pessoa vê, o que fica gravado, se dá para tentar de novo.
- Código estranho e difícil de explicar costuma esconder uma regra que ninguém escreveu. Pergunte por ela.
- Diga o que é regra do negócio e o que só existe por causa do sistema atual.

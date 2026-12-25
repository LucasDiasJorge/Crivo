# Depurar é reduzir a busca

Fonte: Martin Fowler, Refatoração; Winters e outros, Software Engineering at Google

- Reproduza primeiro, com o menor caso que falha. Sem reprodução, diga que a causa é hipótese.
- Uma hipótese por vez: "se for X, então Y aparece". Confira Y antes de mudar o código.
- Leia o erro inteiro, até a causa original, e não só a última linha.
- Confira se a falha já existia antes da mudança. O histórico do Git diz quando começou.
- Corrija a causa, não o sintoma: `if` para nulo, espera fixa e nova tentativa costumam só esconder.
- Duas tentativas sem efeito: desfaça as duas e reveja a hipótese, em vez de empilhar remendo.
- Teste que falha às vezes é defeito com causa. Rodar de novo não corrige.
- Achada a causa, procure o mesmo erro em outros lugares e relate.

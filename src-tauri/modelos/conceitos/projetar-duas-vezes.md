# Projetar duas vezes

Fonte: John Ousterhout, A Philosophy of Software Design; Winters e outros, Software Engineering at Google

- Antes de escolher, esboce duas abordagens bem diferentes, mesmo quando a primeira parece óbvia. Registre só a escolhida e, em uma linha, por que a outra perdeu.
- Compare o mesmo em cada uma: custo de fazer, de manter e de voltar atrás.
- Prefira a interface pequena que esconde muito. Camada que só repassa a chamada não paga o próprio custo.
- Abstração nova só onde a variação já existe. Um `if` em um lugar só continua sendo um `if`.
- Escolha fácil de desfazer: decida e siga. Difícil de desfazer (formato gravado, contrato público, dependência nova): destaque para o dev.
- "Sempre foi assim" não é motivo. Se for a única razão, diga.

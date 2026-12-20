# Testes legíveis: Arrange, Act, Assert

Fonte: padrão AAA (e o Dado/Quando/Então do BDD)

- Cada teste tem três blocos, nesta ordem: preparar (Arrange), agir (Act), conferir (Assert). Uma linha em branco entre eles.
- Uma ação por teste. Se há duas ações, são dois testes.
- O nome do teste diz o comportamento e o resultado: `pedido_sem_itens_e_recusado`, não `teste_pedido_2`.
- Sem lógica no teste (if, laço, cálculo): o valor esperado é literal.
- Falha deve explicar sozinha o que quebrou: compare o valor inteiro, não só "é verdade".

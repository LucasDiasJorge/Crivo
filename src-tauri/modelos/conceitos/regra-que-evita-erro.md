# Instrução para IA: só a que evita um erro

Fonte: prática de harness engineering

- Teste de cada linha: se eu apagar isto, o agente erra? "Escreva código limpo" ele já tenta; "datas em UTC, só a tela converte" ele não adivinha.
- Regra demais dilui a que importa. Na dúvida, deixe de fora.
- O que um comando confere vale mais que instrução: prefira teste, lint ou tipo e escreva o comando para rodar.
- Concreto e verificável: caminho, comando, nome, exemplo. Proibição vem com o que fazer no lugar.
- Boa fonte de regra é o erro que já se repetiu.
- Libere o que é reversível; peça aprovação só para o que não dá para desfazer. Aviso demais é aprovado sem leitura.

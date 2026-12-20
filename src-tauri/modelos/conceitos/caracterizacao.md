# Código legado: testes de caracterização

Fonte: Michael Feathers, Working Effectively with Legacy Code

- Antes de mudar código sem testes, escreva testes que registram o comportamento atual, mesmo que pareça errado. Eles são a rede de segurança da mudança.
- Procure uma "costura" (seam): um ponto onde dá para trocar uma dependência sem editar o código em volta (parâmetro, interface, função injetada).
- Mude em passos pequenos, rodando os testes de caracterização a cada passo.
- Comportamento estranho encontrado vira pendência para o dev, não correção de carona.

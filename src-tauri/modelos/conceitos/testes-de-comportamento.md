# Teste o resultado, não o caminho

Fonte: Winters e outros, Software Engineering at Google; Martin Fowler, Refatoração

- Confira o que o código devolve ou grava, não quais funções ele chamou. Um bom teste só muda quando o requisito muda.
- Use a implementação real quando for rápida e previsível. Simule só relógio, rede e sistema externo.
- Código que fala com o banco se testa com um banco de verdade: simular o banco só testa o simulador.
- Relógio, sorteio e gerador de id entram como parâmetro, para o teste fixar o valor.
- Cada teste monta os próprios dados. Dado compartilhado faz o resultado depender da ordem.
- Ao corrigir um bug, escreva antes o teste que falha por causa dele.
- Prove que o teste serve: quebre o código de propósito, veja-o falhar e desfaça.

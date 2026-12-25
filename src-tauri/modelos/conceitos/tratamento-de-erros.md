# Cada erro, uma reação

Fonte: John Ousterhout, A Philosophy of Software Design; Martin Fowler, Refatoração

- Antes de tratar, classifique: entrada inválida (recuse e diga o que corrigir), regra de negócio (desfecho esperado, faz parte do retorno), passageiro (pode repetir), bug (falhe alto).
- Capture em poucos lugares: onde dá para resolver ou na borda, uma vez, com o contexto. Capturar, registrar e seguir em frente esconde a falha.
- Melhor que tratar um erro é ele não existir: apagar o que já não existe pode ser sucesso.
- Valide tudo antes do primeiro efeito. Erro no meio não deixa trabalho pela metade.
- Conferir antes de gravar não garante unicidade: outro grava no meio. Quem garante é o banco.
- Decida pelo código ou tipo do erro, nunca pelo texto da mensagem.

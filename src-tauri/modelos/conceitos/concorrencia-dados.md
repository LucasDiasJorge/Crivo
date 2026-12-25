# Duas execuções ao mesmo tempo

Fonte: Martin Kleppmann, Designing Data-Intensive Applications

- Procure o ciclo ler, alterar e gravar: duas execuções leem o mesmo valor e uma das gravações some. Carregar, mudar um campo e salvar pelo ORM é esse ciclo.
- "Verifica se existe e depois insere" tem a mesma falha. A garantia é uma restrição de unicidade no banco.
- Correções, na ordem de preferência: operação atômica (`SET saldo = saldo - 10`), gravação condicionada à versão lida, bloqueio.
- Transação não resolve sozinha: depende do nível de isolamento.
- Regra que lê várias linhas e grava em outra (ex.: "ao menos um de plantão") passa pelas duas execuções.
- Chamada externa dentro de transação segura bloqueio e não é desfeita.
- No cenário, escreva a sequência: A lê, B lê, A grava, B grava, resultado errado.

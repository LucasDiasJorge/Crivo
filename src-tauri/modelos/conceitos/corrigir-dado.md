# Corrigir dado com volta

Fonte: Martin Kleppmann, Designing Data-Intensive Applications; prática de operação

- Reverter código não conserta dado gravado: a correção é uma operação nova e precisa da própria volta.
- Antes de alterar, mostre as linhas que serão atingidas, com o mesmo filtro da alteração.
- Guarde os valores antigos das linhas alteradas e diga como restaurá-los.
- Compare quantas linhas mudaram com quantas eram esperadas. Diferente, desfaça tudo.
- Muitas linhas: em lotes, anotando até onde foi, para continuar de onde parou.
- O filtro usa a chave ou a condição do erro, e não "todas as de hoje": outros gravam enquanto o script roda.
- No fim, confira o resultado com uma consulta e diga o que não foi encontrado.

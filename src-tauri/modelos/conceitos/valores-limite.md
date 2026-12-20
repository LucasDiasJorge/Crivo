# Partição de equivalência e valores-limite

Fonte: Glenford Myers, The Art of Software Testing

- Divida as entradas em classes que o sistema trata igual (partições) e teste um representante de cada, válidas e inválidas.
- Os defeitos moram nas bordas: para um limite N, teste N-1, N e N+1. Para faixas, o mínimo e o máximo dos dois lados.
- Sempre inclua: vazio, nulo/ausente, um só elemento, muitos elementos, texto com acento e espaço, valor negativo e zero.
- Na evidência, diga qual partição ou limite cada teste cobre.

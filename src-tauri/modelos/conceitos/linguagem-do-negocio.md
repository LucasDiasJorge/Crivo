# Um termo, um significado

Fonte: Eric Evans, Domain-Driven Design

- Use as palavras de quem conhece o negócio, as mesmas na conversa, na spec e no código.
- Um termo com dois significados (ex.: "cliente" que compra e "cliente" da API) é defeito à espera: aponte e dê um nome a cada um.
- Dois nomes para a mesma coisa também: escolha o que o código já usa.
- O mesmo termo pode mudar de sentido entre módulos ou sistemas. Diga de qual deles está falando e onde um é traduzido para o outro.
- Para cada regra, diga quem a garante: o próprio objeto, o banco ou só a tela. Regra que só a tela garante não está garantida.

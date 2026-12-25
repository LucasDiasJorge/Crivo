# Segurança nas fronteiras

Fonte: Sam Newman, Building Microservices; Martin Kleppmann, Designing Data-Intensive Applications

- Marque onde entra dado que o sistema não controla: tela, URL, cabeçalho, arquivo, fila, resposta de terceiro. Siga cada um até onde ele é usado.
- Validação na tela ajuda a pessoa; quem decide é o servidor.
- Autenticar não é autorizar: trocando o id na requisição, dá para ver ou mudar o que é de outro?
- Consulta usa parâmetro. Nome de coluna e ordenação não aceitam parâmetro: precisam de lista fechada.
- Dado externo não escolhe caminho de arquivo, comando, endereço a chamar nem tipo a instanciar.
- Segredo, token e dado pessoal não vão para log, mensagem de erro nem URL.
- Permissão nova é a mínima. O que acontece se essa credencial vazar?

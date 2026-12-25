# Mudar contrato sem quebrar quem usa

Fonte: Sam Newman, Building Microservices; Winters e outros, Software Engineering at Google (Lei de Hyrum)

- Contrato é tudo o que se observa de fora: campos, mas também ordem, valor padrão, mensagem e código de erro. Alguém depende disso.
- Mudança incompatível em API, evento, banco ou arquivo tem três fases: expandir (aceita o antigo e o novo), migrar quem usa, contrair (remove o antigo).
- Cada fase funciona sozinha e pode ser desfeita. Durante a troca, as duas versões rodam ao mesmo tempo: o código antigo precisa aguentar o dado novo.
- Pior que mudar a forma é manter a forma e mudar o significado: nenhum esquema acusa.
- Valor novo em um enumerado quebra quem não trata o desconhecido.
- Antes de remover, procure quem ainda usa.

# CLAUDE.md

Instruções para agentes de IA neste projeto. Mantenha curto: tudo aqui é lido em toda execução.

O mapa do código está em `docs/analise.html`; as receitas para estender, no `README.md` ("Como estender").

## Toda funcionalidade nova entra no onboard
O onboard é o guia do Crivo dentro do app: `src/componentes/onboard.ts`. Uma funcionalidade só está pronta quando está nele, na mesma entrega:
1. Acrescente um item em `PASSOS`, no passo do assunto dela (ou um passo novo, se for um assunto novo): uma ou duas frases dizendo o que resolve e onde fica na tela.
2. Se a funcionalidade mudou ou saiu do app, mude ou tire o item dela.
3. Rode `npm run i18n` e traduza as frases novas em `ui/i18n/en.json`, `es.json` e `de.json`.

Não entram: correção de bug, refatoração e mudança que quem usa o app não percebe.

## Como rodar e testar
- Tipos e todos os testes (tela e Rust): `npm run check`; só os da tela: `npm test`
- Frases sem tradução: `npm run i18n` (tem que dar "faltam 0")

## Convenções
- Código, comentários e textos em português. Texto de tela sempre dentro de `t("…")`.
- Sem framework e sem bundler no front: HTML montado com `h()` (`src/dom.ts`), cores só pelas variáveis de `ui/styles/tokens.css` e `temas.css`.
- `ui/js/` é gerado pelo `tsc`: edite sempre `src/`.

/**
 * Espelho, em TypeScript, dos tipos que o Rust manda para a tela.
 *
 * A fonte da verdade é o Rust (`src-tauri/src/modelo/` e as structs `Visao*`).
 * Os nomes dos campos são iguais (snake_case) porque o serde grava assim.
 * Mudou um campo lá? Mude em `tipos/` também: o compilador do TS aponta onde quebrou.
 *
 * Só tipos: nada daqui existe no JavaScript. Os nomes que a tela mostra estão em `nomes.ts`.
 */

export type * from "./tipos/task.js";
export type * from "./tipos/visao.js";
export type * from "./tipos/equipe.js";
export type * from "./tipos/projeto.js";
export type * from "./tipos/conexoes.js";

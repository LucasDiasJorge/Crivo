import assert from "node:assert/strict";
import { readdirSync, readFileSync } from "node:fs";
import { test } from "node:test";

const RAIZ = new URL("../", import.meta.url);
/** Arquivos que o Crivo cria nos projetos dos outros, e exemplos. */
const DE_FORA = /ca-01|regras-de-negocio|google\.ts|rustup\.rs|^\./;

const arquivos = ["src", "src-tauri/src", "src-tauri/modelos", "mobile/src", "mobile/ui", "mobile/src-tauri/src", "mobile/plugins", "scripts", "testes", "ui", "docs"].flatMap((pasta) =>
  readdirSync(new URL(pasta, RAIZ), { recursive: true }).map((nome) => `/${pasta}/${nome.replaceAll("\\", "/")}`),
);

for (const doc of ["README.md", "CLAUDE.md", "docs/analise.html"]) {
  test(`todo arquivo citado em ${doc} existe`, () => {
    const citados = new Set(readFileSync(new URL(doc, RAIZ), "utf8").match(/[\w./-]*\w\.(rs|ts|mjs|kt|css|html)\b/g));
    const faltam = [...citados].filter((nome) => !DE_FORA.test(nome) && !arquivos.some((a) => a.endsWith(`/${nome.replace(/^[./]+/, "")}`)));
    assert.deepEqual(faltam, []);
  });
}

// Criado pelo Crivo. Roda os testes desta pasta: um por critério de aceite que o QA
// aprovou. Uso: `node <esta pasta>/rodar.mjs [parte do nome]`, da raiz do projeto.
// Cada teste sai com 0 (passou), 1 (falhou) ou outro código (não deu para testar).
import { spawnSync } from "node:child_process";
import { existsSync, readdirSync } from "node:fs";
import { delimiter, dirname, join, relative } from "node:path";
import { fileURLToPath } from "node:url";

const TIPOS = /*TIPOS*/ {};
const pasta = dirname(fileURLToPath(import.meta.url));
const filtro = process.argv[2] ?? "";

const naMaquina = (programa) => {
  const finais = process.platform === "win32" ? [".exe", ".cmd", ".bat"] : [""];
  return (process.env.PATH ?? "").split(delimiter).some((p) => finais.some((f) => existsSync(join(p, programa + f))));
};
const listar = (dir) => readdirSync(dir, { withFileTypes: true }).flatMap((e) => (e.isDirectory() ? listar(join(dir, e.name)) : [join(dir, e.name)]));

const todos = listar(pasta).filter((a) => dirname(a) !== pasta && a.includes(filtro)).sort();
let ruins = 0;
const contar = (nome, codigo, saida) => {
  if (codigo === 0) return console.log(`ok      ${nome}`);
  ruins++;
  console.log(`${codigo === 1 ? "FALHOU " : "ERRO   "} ${nome}`);
  if (saida.trim()) console.log(saida.trim().replace(/^/gm, "        "));
};

for (const arquivo of todos.filter((a) => !a.endsWith(".spec.ts"))) {
  const tipo = TIPOS[arquivo.split(".").pop()];
  if (!tipo) continue;
  const nome = relative(process.cwd(), arquivo);
  const programa = tipo.programas.find(naMaquina);
  if (!programa) {
    contar(nome, 2, `Falta ${tipo.programas.join(" ou ")} nesta máquina.`);
    continue;
  }
  const r = spawnSync(programa, [...tipo.argumentos, arquivo], { encoding: "utf8", timeout: 300_000 });
  contar(nome, r.status ?? 2, `${r.stdout ?? ""}${r.stderr ?? ""}`);
}

const telas = todos.filter((a) => a.endsWith(".spec.ts"));
if (telas.length) {
  // Os filtros do Playwright são expressões regulares, com `/` em qualquer sistema.
  const nomes = telas.map((a) => relative(pasta, a).replaceAll("\\", "/").replaceAll(".", "\\."));
  const config = relative(process.cwd(), join(pasta, "playwright.config.cjs"));
  const r = spawnSync("npx", ["playwright", "test", "--config", config, ...nomes], { stdio: "inherit", shell: process.platform === "win32" });
  contar(`Playwright (${telas.length})`, r.status ?? 2, "");
}

console.log(`\n${ruins ? `${ruins} não passaram.` : "Todos passaram."}`);
process.exit(ruins ? 1 : 0);

// Confere os dicionários de idioma (ui/i18n/<idioma>.json).
//
// Junta as frases que a tela mostra:
// - do TypeScript: o primeiro argumento de cada t("…") em src/ e mobile/src/;
// - do Rust: as mensagens que chegam à tela (erros, gates, histórico,
//   progresso, nomes), com os marcadores {}, {nome} e {x:.1} trocados por
//   {0}, {1}… (a tela acha a tradução pelo modelo: veja src/i18n.ts).
// e diz, para cada idioma, o que falta traduzir e o que sobrou (não é mais usado).
//
// Uso:
//   npm run i18n                       resumo do que falta e do que sobra
//   node scripts/i18n.mjs --listar     todas as frases, uma por linha (JSON)
import { readFileSync, readdirSync, statSync, writeFileSync } from "node:fs";
import path from "node:path";
import { createRequire } from "node:module";

const require = createRequire(import.meta.url);
const ts = require("typescript");
const raiz = path.resolve(path.dirname(new URL(import.meta.url).pathname.replace(/^\/([A-Z]:)/, "$1")), "..");

function listar(dir, ext) {
  const saida = [];
  for (const nome of readdirSync(dir)) {
    const caminho = path.join(dir, nome);
    if (statSync(caminho).isDirectory()) saida.push(...listar(caminho, ext));
    else if (caminho.endsWith(ext) && !caminho.endsWith(".d.ts")) saida.push(caminho);
  }
  return saida;
}

// --- TypeScript: t("…") ----------------------------------------------------------

function frasesDoTypeScript() {
  const frases = new Set();
  for (const arquivo of [...listar(path.join(raiz, "src"), ".ts"), ...listar(path.join(raiz, "mobile", "src"), ".ts")]) {
    const fonte = ts.createSourceFile(arquivo, readFileSync(arquivo, "utf8"), ts.ScriptTarget.ES2022, true);
    const visitar = (n) => {
      if (ts.isCallExpression(n) && ts.isIdentifier(n.expression) && n.expression.text === "t") {
        const a = n.arguments[0];
        if (a && (ts.isStringLiteral(a) || ts.isNoSubstitutionTemplateLiteral(a))) frases.add(a.text);
      }
      ts.forEachChild(n, visitar);
    };
    visitar(fonte);
  }
  return frases;
}

// --- Rust: as mensagens que chegam à tela ------------------------------------------

/** Arquivos cujo texto não vai para a tela (é dos agentes de IA ou dos testes): ficam de fora. */
const RUST_DE_FORA = /[\\/](prompts[\\/]\w+|relatorio|i18n|apoio|testes|de_verdade)\.rs$/;

/** Modelos sem letras que a tela precisa (só traduzem as partes: "QA → Concluída."). */
const EXTRAS = ["{0} → {1}."];

function pareceFrase(s) {
  if (!/[A-Za-zÀ-ÿ]{2,}/.test(s)) return false;
  // "{\"x\": 1}" é JSON, não frase; "{}: seguem na descrição do PR." é frase.
  if (/^--|^[a-z_]+$|^[a-z]+(-[a-z]+)+$|^\.|^\{\s*"|^https?:|\.(json|md|rs|ts|env|toml|exe|cmd|html)$/.test(s)) return false;
  if (/^[A-Z_]+$/.test(s)) return false; // CONSTANTES
  if (/[À-ÿ]/.test(s)) return true;
  if (/\s/.test(s) && /^[A-ZÀ-Ý{]/.test(s)) return true;
  return false;
}

/** "Nota {nota:.1}, mínima {}." → "Nota {0}, mínima {1}." */
function normalizarFormato(s) {
  let i = 0;
  return s
    .replace(/\{\{/g, "\u0001")
    .replace(/\}\}/g, "\u0002")
    .replace(/\{[^{}]*\}/g, () => `{${i++}}`)
    .replace(/\u0001/g, "{")
    .replace(/\u0002/g, "}");
}

function frasesDoRust() {
  const frases = new Set(EXTRAS);
  for (const arquivo of listar(path.join(raiz, "src-tauri", "src"), ".rs")) {
    if (RUST_DE_FORA.test(arquivo)) continue;
    let texto = readFileSync(arquivo, "utf8");
    const testes = texto.search(/#\[cfg\(test\)\]\r?\nmod /);
    if (testes >= 0) texto = texto.slice(0, testes);
    // Tira os comentários (// e //!) para não pegar texto deles.
    texto = texto.replace(/^\s*\/\/.*$/gm, "");
    for (const m of texto.matchAll(/(?<![r#\w])"((?:[^"\\]|\\.)*)"/g)) {
      const bruto = m[1].replace(/\\n/g, "\n").replace(/\\"/g, '"').replace(/\\\\/g, "\\");
      if (bruto.includes("\n")) continue;
      if (!pareceFrase(bruto)) continue;
      const frase = normalizarFormato(bruto);
      if (/^(\{\d+\}\s*)+$/.test(frase)) continue;
      frases.add(frase);
    }
  }
  return frases;
}

// --- Relatório ---------------------------------------------------------------------

const todas = new Set([...frasesDoTypeScript(), ...frasesDoRust()]);
if (process.argv.includes("--listar")) {
  writeFileSync(1, JSON.stringify([...todas].sort((a, b) => a.localeCompare(b, "pt")), null, 1) + "\n");
  process.exit(0);
}
let problemas = 0;
for (const arquivo of readdirSync(path.join(raiz, "ui", "i18n")).filter((n) => n.endsWith(".json"))) {
  const dic = JSON.parse(readFileSync(path.join(raiz, "ui", "i18n", arquivo), "utf8"));
  const faltam = [...todas].filter((f) => !(f in dic));
  const sobram = Object.keys(dic).filter((k) => !todas.has(k));
  problemas += faltam.length;
  console.log(`${arquivo}: ${Object.keys(dic).length} frases · faltam ${faltam.length} · sobram ${sobram.length}`);
  for (const f of faltam.slice(0, 15)) console.log(`  falta: ${f}`);
  if (faltam.length > 15) console.log(`  … e mais ${faltam.length - 15}`);
  for (const f of sobram.slice(0, 5)) console.log(`  sobra: ${f}`);
}
console.log(`${todas.size} frases no código.`);
process.exitCode = problemas ? 1 : 0;

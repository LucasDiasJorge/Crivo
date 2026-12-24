// POC do diff: copia o Monaco (o editor do VS Code) do node_modules para
// ui/vendor/monaco/, de onde src/componentes/diff.ts o carrega. Rodado por
// `npm run build:ts` e `npm run watch`. A pasta de destino é gerada.
//
// Fica de fora o que o diff não usa: os serviços de linguagem (o de TypeScript
// sozinho tem 7 MB) e as traduções dos menus dele.
import { cpSync, readdirSync, rmSync } from "node:fs";
import path from "node:path";

const origem = "node_modules/monaco-editor";
const destino = "ui/vendor/monaco";
const FORA = /[\\/](nls[\\/]lang|assets)([\\/]|$)/;

rmSync(destino, { recursive: true, force: true });
cpSync(`${origem}/min/vs`, `${destino}/vs`, { recursive: true, filter: (arquivo) => !FORA.test(path.normalize(arquivo)) });
cpSync(`${origem}/LICENSE`, `${destino}/LICENSE`);
// O que calcula o diff, fora da tela. O nome vem com um hash: aqui ele fica fixo.
const [trabalhador] = readdirSync(`${origem}/min/vs/assets`).filter((n) => /^editor\.worker-.*\.js$/.test(n));
if (!trabalhador) throw new Error("O Monaco mudou de formato: não achei o editor.worker em min/vs/assets.");
cpSync(`${origem}/min/vs/assets/${trabalhador}`, `${destino}/editor.worker.js`);
console.log(`Monaco copiado para ${destino}`);

// Apoio do workflow que publica as releases (.github/workflows/release.yml).
//
// Uso:
//   node scripts/release.mjs versao         a versão do app; falha se algum arquivo
//                                           tiver outra ou se faltarem as notas dela
//   node scripts/release.mjs notas [chave]  o texto da release: docs/notas/<versão>.md
//                                           e a tabela de arquivos. "nova" avisa que a
//                                           assinatura do APK mudou
import { existsSync, readFileSync } from "node:fs";

const ler = (arquivo) => readFileSync(new URL(`../${arquivo}`, import.meta.url), "utf8");
const doJson = (arquivo) => [[arquivo, JSON.parse(ler(arquivo)).version]];
const doCargo = (arquivo) => [[arquivo, /^version = "(.+)"/m.exec(ler(arquivo))?.[1]]];
/** Os pacotes do próprio projeto no Cargo.lock (os de fora têm outra versão). */
const doLock = (arquivo, ...pacotes) =>
  pacotes.map((nome) => [`${arquivo} (${nome})`, new RegExp(`name = "${nome}"\\r?\\nversion = "(.+)"`).exec(ler(arquivo))?.[1]]);

function versao() {
  const certa = JSON.parse(ler("src-tauri/tauri.conf.json")).version;
  const problemas = [
    ...doCargo("src-tauri/Cargo.toml"),
    ...doLock("src-tauri/Cargo.lock", "crivo"),
    ...doJson("mobile/src-tauri/tauri.conf.json"),
    ...doCargo("mobile/src-tauri/Cargo.toml"),
    ...doLock("mobile/src-tauri/Cargo.lock", "crivo-mobile", "tauri-plugin-crivo-widgets"),
    ...doCargo("mobile/plugins/widgets/Cargo.toml"),
    ["mobile/src/api.ts", /VERSAO = "(.+)"/.exec(ler("mobile/src/api.ts"))?.[1]],
    ...doJson("package.json"),
    ...doJson("package-lock.json"),
    ...[...ler("README.md").matchAll(/Crivo_(\d+\.\d+\.\d+)_/g)].map((m) => ["README.md (tabela de download)", m[1]]),
  ]
    .filter(([, v]) => v !== certa)
    .map(([onde, v]) => `${onde} está em ${v ?? "nenhuma versão"}, e src-tauri/tauri.conf.json em ${certa}.`);
  if (!/^\d+\.\d+\.\d+$/.test(certa)) problemas.push(`A versão ${certa} não está no formato X.Y.Z, que o aviso de versão nova espera.`);
  if (!existsSync(new URL(`../docs/notas/${certa}.md`, import.meta.url))) problemas.push(`Faltam as notas da versão: docs/notas/${certa}.md.`);
  if (problemas.length) {
    // "::error::" vira um aviso na página da execução, no GitHub.
    for (const p of problemas) console.error(`::error::${p}`);
    process.exit(1);
  }
  return certa;
}

function notas(chave) {
  const v = versao();
  const assinatura = chave === "nova" ? " A assinatura mudou: desinstale a versão anterior antes e conecte o celular de novo" : "";
  return `${ler(`docs/notas/${v}.md`).trim()}

## Arquivos

| Arquivo | Para |
|---|---|
| \`Crivo_${v}_x64-setup.exe\` | Windows 10/11. Não é assinado: o SmartScreen avisa ("Mais informações" › "Executar assim mesmo"). Precisa do Claude Code 2.1.38 ou mais novo, instalado e logado |
| \`Crivo_${v}_android.apk\` | Android 7+. APK de depuração: instale permitindo "fontes desconhecidas".${assinatura} |
| \`SHA256SUMS.txt\` | Os hashes dos dois |`;
}

const [comando, argumento] = process.argv.slice(2);
if (comando === "versao") console.log(versao());
else if (comando === "notas") console.log(notas(argumento));
else {
  console.error("Uso: node scripts/release.mjs versao | notas [nova]");
  process.exit(1);
}

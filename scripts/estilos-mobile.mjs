// Copia o CSS e os dicionários de idioma da tela do PC para o app do celular
// (mobile/ui/base/ e mobile/ui/i18n/), que usa o mesmo design e os mesmos
// textos. Rodado por `npm run build:mobile`. As pastas de destino são geradas:
// edite sempre os originais em ui/styles/ e ui/i18n/.
import { cpSync, mkdirSync, readdirSync } from "node:fs";

const arquivos = ["tokens.css", "temas.css", "base.css", "componentes.css", "texto.css", "task.css", "qa.css"];
mkdirSync("mobile/ui/base", { recursive: true });
for (const arquivo of arquivos) {
  cpSync(`ui/styles/${arquivo}`, `mobile/ui/base/${arquivo}`);
}
const idiomas = readdirSync("ui/i18n").filter((n) => n.endsWith(".json"));
mkdirSync("mobile/ui/i18n", { recursive: true });
for (const arquivo of idiomas) {
  cpSync(`ui/i18n/${arquivo}`, `mobile/ui/i18n/${arquivo}`);
}
console.log(`copiados para o celular: ${arquivos.join(", ")} e os idiomas ${idiomas.join(", ")}`);

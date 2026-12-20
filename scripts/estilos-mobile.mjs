// Copia o CSS da tela do PC para o app do celular (mobile/ui/base/), que usa o
// mesmo design. Rodado por `npm run build:mobile`. A pasta de destino é gerada:
// edite sempre o original em ui/styles/.
import { cpSync, mkdirSync } from "node:fs";

const arquivos = ["tokens.css", "temas.css", "base.css", "componentes.css"];
mkdirSync("mobile/ui/base", { recursive: true });
for (const arquivo of arquivos) {
  cpSync(`ui/styles/${arquivo}`, `mobile/ui/base/${arquivo}`);
}
console.log(`estilos copiados para mobile/ui/base: ${arquivos.join(", ")}`);

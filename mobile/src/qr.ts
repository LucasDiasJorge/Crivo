import { t } from "../../src/i18n.js";
/**
 * Conectar pelo QR code: o PC mostra um QR em Celular › Ligar com o texto
 * `crivo://conectar?e=<endereço>&c=<código>` (veja `remoto::convite` no Rust).
 * O celular lê com a câmera (plugin oficial barcode-scanner do Tauri, só no
 * app Android) e conecta sem digitar nada.
 */

/** O plugin, como o Tauri o expõe com `withGlobalTauri` (api-iife.js do plugin). */
interface LeitorDeCodigo {
  requestPermissions(): Promise<string>;
  scan(opcoes: { windowed: boolean; formats: string[] }): Promise<{ content: string }>;
}

function leitor(): LeitorDeCodigo | null {
  const tauri = window.__TAURI__ as unknown as { barcodeScanner?: LeitorDeCodigo } | undefined;
  return tauri?.barcodeScanner ?? null;
}

/** Dá para ler QR aqui? (No navegador do PC, não.) */
export function temCamera(): boolean {
  return leitor() !== null;
}

/** Abre a câmera e devolve o texto do QR lido. */
export async function lerQr(): Promise<string> {
  const l = leitor();
  if (!l) throw new Error(t("A câmera só funciona no app do celular."));
  const permissao = await l.requestPermissions();
  if (permissao !== "granted") throw new Error(t("Sem permissão para usar a câmera. Libere nas configurações do Android."));
  return (await l.scan({ windowed: false, formats: ["QR_CODE"] })).content;
}

/** `crivo://conectar?e=…&c=…` → endereço e código. Outro texto → `null`. */
export function lerConviteQr(texto: string): { endereco: string; codigo: string } | null {
  const m = /^crivo:\/\/conectar\?(.*)$/.exec(texto.trim());
  if (!m) return null;
  const partes = new URLSearchParams(m[1]);
  const endereco = partes.get("e") ?? "";
  const codigo = partes.get("c") ?? "";
  return endereco && codigo ? { endereco, codigo } : null;
}

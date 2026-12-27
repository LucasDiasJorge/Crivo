/**
 * Os idiomas da tela: português (o original), inglês, espanhol e alemão.
 *
 * Os textos ficam no código em português, dentro de `t("…")`. O dicionário do
 * idioma escolhido (ui/i18n/<idioma>.json) traduz cada um pela própria frase em
 * português; o que não tiver tradução aparece em português. Quem carrega o
 * dicionário é o tema-inicial.ts, antes de qualquer módulo: assim até as
 * constantes de módulo (os nomes das etapas, por exemplo) já saem traduzidas.
 *
 * - `t("Gate com {n} pendências.", { n })`: um texto daqui, com valores.
 * - `traduzir(texto)`: um texto que veio do Rust (gate, erro, histórico,
 *   progresso). Acha pela frase inteira ou por um modelo com marcadores, como
 *   "Nota {0}, mínima {1}."; as partes do meio também são traduzidas, se der.
 *
 * Para uma frase nova: ponha a frase em português como chave nos três
 * dicionários. `npm run i18n` lista o que falta em cada um.
 */

export type Idioma = "pt" | "en" | "es" | "de";

/** O idioma escolhido (vem com a aparência; o tema-inicial.ts guarda em `__IDIOMA__`). */
export function idiomaAtual(): Idioma {
  return (window.__IDIOMA__ as Idioma | undefined) ?? "pt";
}

/**
 * O "locale" do idioma, para datas e números (o formato muda com o idioma:
 * "20/12" em português, "12/20" em inglês; "0,42" e "0.42").
 */
export function localDoIdioma(): string {
  return { pt: "pt-BR", en: "en-US", es: "es-ES", de: "de-DE" }[idiomaAtual()];
}

/** 8.25 com 1 casa → "8,3" (pt, es, de) ou "8.3" (en). */
export function numero(valor: number, casas = 0): string {
  return valor.toLocaleString(localDoIdioma(), { minimumFractionDigits: casas, maximumFractionDigits: casas });
}

const dicionario = (): Record<string, string> => window.__I18N__ ?? {};

/** Troca os `{nome}` do modelo pelos valores. */
function preencher(modelo: string, valores: Record<string, unknown>): string {
  return modelo.replace(/\{(\w+)\}/g, (marca, nome: string) => (nome in valores ? String(valores[nome]) : marca));
}

/** Um texto da tela. Sem tradução, fica o português. */
export function t(texto: string, valores?: Record<string, unknown>): string {
  const base = dicionario()[texto] ?? texto;
  return valores ? preencher(base, valores) : base;
}

// --- Textos que vêm do Rust ------------------------------------------------------

interface Modelo {
  re: RegExp;
  /** Quantas letras ele tem fora dos marcadores. */
  fixo: number;
  nomes: string[];
  destino: string;
}

let modelos: Modelo[] | null = null;

/**
 * As chaves com marcadores ("Nota {0}, mínima {1}.") viram expressões regulares, uma vez.
 * Só as do Rust, que são numeradas: "{v} de {total}", da tela, casaria com qualquer frase
 * que um agente escreveu, e ela sairia traduzida pela metade.
 */
function compilar(): Modelo[] {
  const lista: Modelo[] = [];
  for (const [chave, destino] of Object.entries(dicionario())) {
    if (!/\{\d+\}/.test(chave)) continue;
    const nomes: string[] = [];
    const fonte = chave
      .split(/(\{\w+\})/)
      .map((parte) => {
        const marca = /^\{(\w+)\}$/.exec(parte);
        if (marca) {
          nomes.push(marca[1]);
          return "([\\s\\S]*?)";
        }
        return parte.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
      })
      .join("");
    lista.push({ re: new RegExp(`^${fonte}$`), fixo: chave.replace(/\{\w+\}/g, "").length, nomes, destino });
  }
  // Os mais específicos (mais texto fixo) primeiro.
  return lista.sort((a, b) => b.fixo - a.fixo);
}

/** Um texto pronto que veio do Rust, em português. */
export function traduzir(texto: string): string {
  if (!texto || idiomaAtual() === "pt") return texto;
  const exato = dicionario()[texto];
  if (exato !== undefined) return exato;
  if (texto.includes("\n")) return texto.split("\n").map(traduzir).join("\n");
  modelos ??= compilar();
  for (const m of modelos) {
    const achou = m.re.exec(texto);
    if (!achou) continue;
    const valores: Record<string, string> = {};
    m.nomes.forEach((nome, i) => (valores[nome] = traduzir(achou[i + 1])));
    return preencher(m.destino, valores);
  }
  return texto;
}

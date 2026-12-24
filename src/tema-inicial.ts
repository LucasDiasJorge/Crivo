/**
 * Aplica o tema ANTES da primeira pintura da tela.
 *
 * Diferente dos outros arquivos, este não é um módulo (não tem import/export):
 * vira um script comum, carregado no <head> do index.html antes do CSS. O
 * navegador espera ele rodar para desenhar, então a tela já nasce no tema
 * certo, sem piscar no padrão.
 *
 * De onde vem a escolha: o Rust injeta `window.__APARENCIA__` na página antes de
 * qualquer script (veja `aparencia::script_inicial` em src-tauri/src/aparencia.rs).
 *
 * Como não é módulo, o que é declarado aqui fica global: os módulos (por exemplo
 * src/componentes/aparencia.ts) usam `aplicarAparenciaNaPagina` e os tipos abaixo
 * sem importar.
 */

/** Espelho do enum `Tema` do Rust. */
type TemaApp = "quente" | "preto_branco" | "minimo_plus" | "vidro" | "grafite" | "floresta" | "aurora";
/** Espelho do enum `Modo` do Rust. */
type ModoApp = "sistema" | "claro" | "escuro";
/** Espelho do enum `Efeito` do Rust. */
type EfeitoApp = "mica" | "acrilico";

/** Espelho do enum `Idioma` do Rust. */
type IdiomaApp = "pt" | "en" | "es" | "de";

/** Espelho da struct `Aparencia` do Rust. */
interface Aparencia {
  tema: TemaApp;
  modo: ModoApp;
  efeito: EfeitoApp;
  /** O idioma da tela (e das respostas dos agentes). */
  idioma?: IdiomaApp;
}

const APARENCIA_PADRAO: Aparencia = { tema: "quente", modo: "sistema", efeito: "mica", idioma: "pt" };

/** O sistema operacional está no modo escuro? */
function sistemaEscuro(): boolean {
  return window.matchMedia("(prefers-color-scheme: dark)").matches;
}

/**
 * Põe `data-tema` e `data-modo` no <html>; o temas.css faz o resto.
 * O modo "sistema" vira "claro" ou "escuro" aqui, então o CSS só conhece esses dois.
 */
function aplicarAparenciaNaPagina(aparencia: Aparencia): void {
  const escuro = aparencia.modo === "escuro" || (aparencia.modo === "sistema" && sistemaEscuro());
  const raiz = document.documentElement;
  raiz.dataset.tema = aparencia.tema;
  raiz.dataset.modo = escuro ? "escuro" : "claro";
}

/**
 * A aparência guardada no navegador. O app do PC não usa (o Rust injeta a
 * dele); o do celular guarda aqui a aparência do PC a cada conexão, para
 * já abrir igual ao PC.
 */
function aparenciaGuardada(): Aparencia | null {
  try {
    const texto = localStorage.getItem("crivo-aparencia");
    return texto ? (JSON.parse(texto) as Aparencia) : null;
  } catch {
    return null;
  }
}

/** Chave da aparência escolhida nesta janela, na sessionStorage. */
const CHAVE_APARENCIA_DA_SESSAO = "crivo-aparencia-sessao";

/**
 * Lembra a aparência escolhida nesta janela, para o próximo recarregamento.
 *
 * Por que existe: o `window.__APARENCIA__` que o Rust injeta é fixado quando a
 * janela nasce. Ao trocar o idioma a página recarrega, e sem isto ela voltaria
 * com a escolha antiga. A sessionStorage sobrevive ao recarregamento, mas não
 * a fechar o app: na próxima abertura vale de novo o que o Rust injetar.
 */
function lembrarAparenciaNaSessao(aparencia: Aparencia): void {
  try {
    sessionStorage.setItem(CHAVE_APARENCIA_DA_SESSAO, JSON.stringify(aparencia));
  } catch {
    // Sem sessionStorage: o recarregamento usa o que o Rust injetou.
  }
}

/** A aparência lembrada por `lembrarAparenciaNaSessao`, se houver. */
function aparenciaDaSessao(): Aparencia | null {
  try {
    const texto = sessionStorage.getItem(CHAVE_APARENCIA_DA_SESSAO);
    return texto ? (JSON.parse(texto) as Aparencia) : null;
  } catch {
    return null;
  }
}

/**
 * Carrega o dicionário do idioma (ui/i18n/<idioma>.json) em `window.__I18N__`.
 *
 * Síncrono de propósito: este script roda antes dos módulos, e os módulos já
 * usam `t()` ao carregar (os nomes das etapas, por exemplo). O arquivo vem do
 * próprio app (não da rede), então a espera é de milissegundos.
 */
function carregarIdioma(idioma: IdiomaApp): void {
  window.__IDIOMA__ = idioma;
  document.documentElement.lang = { pt: "pt-BR", en: "en", es: "es", de: "de" }[idioma] ?? "pt-BR";
  if (idioma === "pt") return;
  try {
    const pedido = new XMLHttpRequest();
    pedido.open("GET", `i18n/${idioma}.json`, false);
    pedido.send();
    if (pedido.status === 200 || pedido.status === 0) window.__I18N__ = JSON.parse(pedido.responseText) as Record<string, string>;
  } catch {
    // Sem dicionário, a tela fica em português.
  }
}

// A ordem importa: a escolha feita nesta janela (recarregou) vem antes da injetada.
const aparenciaInicial = aparenciaDaSessao() ?? window.__APARENCIA__ ?? aparenciaGuardada() ?? APARENCIA_PADRAO;
aplicarAparenciaNaPagina(aparenciaInicial);
carregarIdioma(aparenciaInicial.idioma ?? "pt");

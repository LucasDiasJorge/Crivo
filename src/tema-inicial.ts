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
type TemaApp = "quente" | "preto_branco" | "vidro";
/** Espelho do enum `Modo` do Rust. */
type ModoApp = "sistema" | "claro" | "escuro";
/** Espelho do enum `Efeito` do Rust. */
type EfeitoApp = "mica" | "acrilico";

/** Espelho da struct `Aparencia` do Rust. */
interface Aparencia {
  tema: TemaApp;
  modo: ModoApp;
  efeito: EfeitoApp;
}

const APARENCIA_PADRAO: Aparencia = { tema: "quente", modo: "sistema", efeito: "mica" };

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

aplicarAparenciaNaPagina(window.__APARENCIA__ ?? aparenciaGuardada() ?? APARENCIA_PADRAO);

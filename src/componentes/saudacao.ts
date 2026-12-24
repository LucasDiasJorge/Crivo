/**
 * A saudação do Início: "Bom dia, Lucas" e uma frase que combina com a hora.
 *
 * Para uma frase nova, acrescente em `FRASES` (ou em `FIM_DE_SEMANA`) e traduza
 * em ui/i18n/. O nome vem do usuário do sistema (usuario.rs); sem ele, a
 * saudação sai sem nome.
 */

import { api } from "../api.js";
import { h } from "../dom.js";
import { t } from "../i18n.js";

type Periodo = "madrugada" | "manha" | "tarde" | "noite";

const CUMPRIMENTO: Record<Periodo, string> = {
  madrugada: t("Boa madrugada"),
  manha: t("Bom dia"),
  tarde: t("Boa tarde"),
  noite: t("Boa noite"),
};

const FRASES: Record<Periodo, string[]> = {
  madrugada: [t("Programando a essas horas?"), t("O bug não dorme, mas você precisa."), t("Deploy de madrugada, não, né?"), t("Só mais um commit e cama, combinado?")],
  manha: [t("Programando a essas horas?"), t("Café primeiro, código depois."), t("O que vamos entregar hoje?"), t("Por onde a gente começa?")],
  tarde: [t("Bora fechar mais uma entrega?"), t("O café da tarde já saiu?"), t("Em que vamos mexer agora?"), t("Ainda dá tempo de mais uma task.")],
  noite: [t("Programando a essas horas?"), t("Só mais uma task e chega, combinado?"), t("O código ainda vai estar aqui amanhã."), t("Hora extra ou projeto pessoal?")],
};

const FIM_DE_SEMANA = [t("Código no fim de semana?"), t("Projeto pessoal ou prazo apertado?")];

function periodoDe(hora: number): Periodo {
  if (hora < 5) return "madrugada";
  if (hora < 12) return "manha";
  return hora < 18 ? "tarde" : "noite";
}

/** Sorteado uma vez por abertura do app: a frase não troca a cada redesenho da tela. */
const SORTE = Math.random();

/** O nome, pedido ao Rust uma vez (`undefined` = ainda não chegou). */
let nome: string | null | undefined;

export function saudacao(agora = new Date()): HTMLElement {
  const periodo = periodoDe(agora.getHours());
  const fimDeSemana = agora.getDay() === 0 || agora.getDay() === 6;
  const frases = fimDeSemana ? [...FRASES[periodo], ...FIM_DE_SEMANA] : FRASES[periodo];

  const titulo = h("h1", null);
  const escrever = () => (titulo.textContent = nome ? `${CUMPRIMENTO[periodo]}, ${nome}` : CUMPRIMENTO[periodo]);
  escrever();
  if (nome === undefined) {
    api
      .nomeUsuario()
      .then((n) => (nome = n))
      .catch(() => (nome = null)) // fora do app
      .finally(escrever);
  }
  return h("header", { class: "saudacao" }, titulo, h("p", { class: "suave-texto" }, frases[Math.floor(SORTE * frases.length)]));
}

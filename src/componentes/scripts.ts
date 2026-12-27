/**
 * Os scripts da task (etapa Concluída): você pede um insert de configuração, uma
 * carga, um ajuste no banco; o Roteirista escreve, e só você roda, com os
 * argumentos deste formulário. "Simular" mostra o que ele faria, sem mudar nada.
 *
 * O lado do Rust: scripts_da_task.rs (conferir e rodar) e skills/scripts.md (o
 * contrato que todo script cumpre).
 */

import { apagarScript, rodarScript } from "../acoes/codigo.js";
import { abrirArquivo } from "../acoes/projeto.js";
import { executar } from "../acoes/task.js";
import { dataCurta, duracao, h } from "../dom.js";
import { definir, estado } from "../estado.js";
import type { ArgumentoScript, ExecucaoScript, ScriptDaTask, VisaoTask } from "../tipos.js";
import { editarVariaveisDaTask } from "./ambiente-task.js";
import { perguntar } from "./dialogo.js";
import { t, traduzir } from "../i18n.js";

/** O pedido e os valores que você digitou, por task e por script: só desta tela. */
const pedidos = new Map<string, string>();
const preenchidos = new Map<string, Record<string, string>>();

export function cartaoScripts(v: VisaoTask): HTMLElement {
  const id = v.task.id;
  const ocupado = estado.executando !== null;
  const criar = h("button", { class: "botao primario", type: "submit", disabled: ocupado || !pedidos.get(id)?.trim() }, t("Criar script"));
  const pedido = h("textarea", {
    rows: 2,
    value: pedidos.get(id) ?? "",
    "aria-label": t("O que o script tem que fazer"),
    placeholder: t("Ex.: um insert da configuração desta tela, para eu escolher o perfil e a ordem no menu"),
    oninput: () => {
      pedidos.set(id, pedido.value);
      criar.disabled = ocupado || !pedido.value.trim();
    },
  });
  const pedir = async (e: Event) => {
    e.preventDefault();
    const texto = pedido.value.trim();
    // Sai antes: a tela se redesenha assim que o script chega. Falhou? O pedido volta.
    pedidos.delete(id);
    if (await executar("scripts", texto)) return;
    pedidos.set(id, texto);
    definir({});
  };
  return h(
    "section",
    { class: "cartao" },
    h("div", { class: "cartao-topo" }, h("h2", null, t("Scripts da task")), h("span", { class: "selo" }, t("opcional"))),
    h("p", { class: "suave-texto" }, t("Falta um insert, uma carga, um ajuste no banco? Peça ao Roteirista. Ele escreve e não roda nada: quem roda é você, com os argumentos que escolher.")),
    v.task.scripts.map((s) => cartaoScript(v, s, ocupado)),
    h("form", { class: "coluna", onsubmit: pedir }, pedido, h("div", { class: "botoes" }, criar)),
  );
}

function cartaoScript(v: VisaoTask, s: ScriptDaTask, ocupado: boolean): HTMLElement {
  const chave = `${v.task.id}/${s.nome}`;
  const antes = preenchidos.get(chave) ?? s.ultima?.valores ?? {};
  // Só os argumentos que o script tem hoje (ele pode ter mudado desde então).
  const valores = Object.fromEntries(s.argumentos.map((a) => [a.nome, antes[a.nome] ?? a.padrao]));
  preenchidos.set(chave, valores);

  const mudar = async () => {
    const texto = await perguntar({ titulo: t("O que mudar em {titulo}?", { titulo: s.titulo }), texto: t("O Roteirista lê o script como está agora e, se a última vez falhou, a saída dela."), campo: t("Mudança"), multilinha: true, confirmar: t("Pedir") });
    // O nome entre colchetes diz qual script é (veja skills/scripts.md).
    if (texto) await executar("scripts", `[${s.nome}] ${texto}`);
  };
  const form = h(
    "form",
    {
      class: "coluna",
      onsubmit: (e: SubmitEvent) => {
        e.preventDefault();
        void rodarScript(s, { ...valores }, (e.submitter as HTMLButtonElement | null)?.value === "simular");
      },
    },
    s.argumentos.length ? h("div", { class: "campos" }, s.argumentos.map((a) => campoDoArgumento(a, valores))) : null,
    h(
      "div",
      { class: "botoes" },
      s.simula ? h("button", { type: "submit", value: "simular", class: "botao primario", disabled: ocupado || !!s.problema, title: t("Mostra o que ele faria, sem mudar nada") }, t("Simular")) : null,
      h("button", { type: "submit", value: "rodar", class: `botao ${s.simula ? "secundario" : "primario"}`, disabled: ocupado || !!s.problema }, t("Rodar…")),
      h("button", { type: "button", class: "botao fantasma", disabled: ocupado, onclick: mudar }, t("Pedir mudança…")),
      h("button", { type: "button", class: "botao fantasma", disabled: ocupado, onclick: () => apagarScript(s) }, t("Apagar")),
    ),
  );
  const faltam = s.variaveis.filter((n) => !v.ambiente.some((a) => a.nome === n));

  return h(
    "div",
    { class: "cartao suave" },
    h(
      "div",
      { class: "cartao-topo" },
      h("strong", null, s.titulo),
      h("a", { href: "#", class: "mono pequeno-texto", title: t("Abrir o script"), onclick: (e: Event) => (e.preventDefault(), abrirArquivo(`.memoria/tasks/${v.task.id}/scripts/${s.arquivo}`)) }, s.arquivo),
    ),
    h("p", { class: "suave-texto" }, s.descricao),
    s.observacao ? h("p", { class: "pequeno-texto" }, s.observacao) : null,
    s.problema ? h("p", { class: "aviso-script erro" }, t("Este script não roda. Peça uma mudança ao Roteirista. {problema}", { problema: traduzir(s.problema) })) : null,
    !s.simula && !s.problema ? h("p", { class: "aviso-script" }, t("Este script não sabe simular: ele só roda de verdade.")) : null,
    faltam.length
      ? h(
          "p",
          { class: "aviso-script" },
          t("Falta no ambiente da task: {nomes}.", { nomes: faltam.join(", ") }),
          " ",
          h("button", { type: "button", class: "link-acao", onclick: () => editarVariaveisDaTask(v, faltam) }, t("Preencher…")),
        )
      : null,
    form,
    s.ultima ? resultado(s.ultima) : null,
  );
}

function campoDoArgumento(a: ArgumentoScript, valores: Record<string, string>): HTMLElement {
  const dica = a.descricao && a.descricao !== a.nome ? h("small", { class: "pequeno-texto" }, a.descricao) : null;
  const guardar = (e: Event) => (valores[a.nome] = (e.target as HTMLInputElement | HTMLSelectElement).value);
  if (a.tipo === "sim_nao") {
    // Uma caixa sempre diz sim ou não: sem padrão, começa em não.
    valores[a.nome] = String(valores[a.nome] === "true");
    return h(
      "label",
      { class: "opcao" },
      h("input", { type: "checkbox", checked: valores[a.nome] === "true", onchange: (e: Event) => (valores[a.nome] = String((e.target as HTMLInputElement).checked)) }),
      h("span", null, h("span", { class: "mono" }, a.nome), dica ? h("br") : null, dica),
    );
  }
  if (a.tipo === "escolha" && !a.opcoes.includes(valores[a.nome])) valores[a.nome] = "";
  const campo =
    a.tipo === "escolha"
      ? h(
          "select",
          { required: a.obrigatorio, onchange: guardar },
          h("option", { value: "", selected: !valores[a.nome] }, a.obrigatorio ? t("Escolha…") : "—"),
          a.opcoes.map((o) => h("option", { value: o, selected: o === valores[a.nome] }, o)),
        )
      : h("input", { type: a.tipo === "numero" ? "number" : "text", step: a.tipo === "numero" ? "any" : null, value: valores[a.nome], required: a.obrigatorio, placeholder: a.obrigatorio ? "" : t("opcional"), spellcheck: "false", oninput: guardar });
  return h("label", { class: "campo" }, h("span", { class: "mono" }, a.nome), campo, dica);
}

/** O que aconteceu na última vez, com os argumentos que você passou. */
function resultado(u: ExecucaoScript): HTMLElement {
  const [classe, texto] = u.parada
    ? ["aviso", t("parado no meio")]
    : u.ok
      ? u.simulacao
        ? ["destaque", t("simulado")]
        : ["ok", t("rodou")]
      : ["erro", u.simulacao ? t("a simulação falhou") : t("falhou")];
  const argumentos = Object.entries(u.valores).filter(([, valor]) => valor).map(([nome, valor]) => `${nome}=${valor}`);
  return h(
    "div",
    { class: "coluna", style: "gap:6px" },
    h("div", { class: "botoes" }, h("span", { class: `selo ${classe}` }, texto), h("span", { class: "pequeno-texto" }, [dataCurta(u.em), duracao(u.duracao_ms), ...argumentos].join(" · "))),
    u.parada ? h("p", { class: "aviso-script" }, t("Confira o que ele já tinha feito antes de rodar de novo.")) : null,
    h("pre", { class: "saida" }, u.saida || t("(sem saída)")),
  );
}

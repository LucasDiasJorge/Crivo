/**
 * As tags das tasks: as categorias que você cria ao usar (src-tauri/src/tags.rs).
 * `tagsDaTask` é a fileira no topo da task, com o "+ tag"; `filtroDeTags`, a que fica
 * em cima de uma lista de tasks. Serve ao PC e ao celular.
 */

import { h, trocar } from "../dom.js";
import { semAcento } from "../texto.js";
import { t } from "../i18n.js";

interface ComTags {
  /** Ausente num PC com um Crivo anterior. */
  tags?: string[];
}

/** As categorias em uso, com quantas tasks cada uma tem, da maior para a menor. */
function categorias(tasks: ComTags[]): { chave: string; nome: string; n: number }[] {
  const todas = new Map<string, { chave: string; nome: string; n: number }>();
  for (const nome of tasks.flatMap((x) => x.tags ?? [])) {
    // Num workspace, cada projeto pode escrever de um jeito: é a mesma categoria.
    const chave = semAcento(nome);
    const c = todas.get(chave) ?? { chave, nome, n: 0 };
    todas.set(chave, { ...c, n: c.n + 1 });
  }
  return [...todas.values()].sort((a, b) => b.n - a.n || a.nome.localeCompare(b.nome));
}

/** A categoria escolhida no projeto aberto (só da tela). */
let escolhida = { pasta: "", chave: "" };

/**
 * A lista só com a categoria escolhida, e a fileira para escolher: um clique filtra,
 * outro mostra tudo. Sem nenhuma tag em uso não há fileira.
 */
export function filtroDeTags<T extends ComTags>(pasta: string, tasks: T[], redesenhar: () => void): { fileira: HTMLElement | null; tasks: T[] } {
  const todas = categorias(tasks);
  if (escolhida.pasta !== pasta || !todas.some((c) => c.chave === escolhida.chave)) escolhida = { pasta, chave: "" };
  const botao = ({ chave, nome, n }: (typeof todas)[number]) => {
    const ativa = chave === escolhida.chave;
    const alternar = () => {
      escolhida = { pasta, chave: ativa ? "" : chave };
      redesenhar();
    };
    return h("button", { type: "button", class: `filtro${ativa ? " escolhido" : ""}`, "aria-pressed": String(ativa), title: ativa ? t("Mostrar todas as tasks") : "", onclick: alternar }, `${nome} (${n})`);
  };
  return {
    fileira: todas.length ? h("div", { class: "filtros filtro-tags", role: "group", "aria-label": t("Filtrar por tag") }, todas.map(botao)) : null,
    tasks: escolhida.chave ? tasks.filter((x) => x.tags?.some((tag) => semAcento(tag) === escolhida.chave)) : tasks,
  };
}

/**
 * As tags de uma task, para pôr e tirar. `outras` são as tasks de onde vêm as sugestões.
 * `salvar` devolve a lista como ficou, ou `null` se não deu.
 */
export function tagsDaTask(tags: string[] | undefined, outras: ComTags[], salvar: (tags: string[]) => Promise<string[] | null>): HTMLElement | null {
  if (!tags) return null;
  let atuais = tags;
  const chips = h("div", { class: "tags" });
  const desenhar = () =>
    trocar(
      chips,
      atuais.map((tag) =>
        h(
          "span",
          { class: "chip", title: tag },
          h("span", null, tag),
          h("button", { type: "button", "aria-label": t("Tirar a tag {tag}", { tag }), title: t("Tirar"), onclick: () => mudar((x) => x.filter((outra) => outra !== tag)) }, "×"),
        ),
      ),
    );
  // Uma mudança por vez: duas seguidas não se apagam.
  let fila: Promise<void> = Promise.resolve();
  const mudar = (como: (tags: string[]) => string[]) => {
    fila = fila.then(async () => {
      atuais = (await salvar(como(atuais))) ?? atuais;
      desenhar();
    });
  };

  const mais = h("button", { type: "button", class: "botao fantasma pequeno", title: t("Uma categoria sua, para achar e filtrar as tasks"), onclick: () => abrir() }, t("+ tag"));
  const sugestoes = h("datalist", { id: "tags-em-uso" });
  const por = () => {
    const novas = campo.value.split(",").filter((x) => x.trim());
    campo.value = "";
    if (novas.length) mudar((x) => [...x, ...novas]);
  };
  /** Enter ou vírgula põe a tag e já pede a próxima; sair do campo também põe; Esc desiste. */
  const campo = h("input", {
    type: "text",
    list: sugestoes.id,
    maxlength: 40,
    placeholder: t("nova tag"),
    "aria-label": t("Nova tag"),
    onblur: () => {
      por();
      campo.replaceWith(mais);
    },
    onkeydown: (e: KeyboardEvent) => {
      if (e.isComposing) return;
      if (e.key === "Enter" || e.key === ",") {
        e.preventDefault();
        por();
      } else if (e.key === "Escape") {
        campo.value = "";
        campo.blur();
        mais.focus();
      }
    },
  });
  const abrir = () => {
    trocar(sugestoes, categorias(outras).filter((c) => !atuais.some((x) => semAcento(x) === c.chave)).map((c) => h("option", { value: c.nome })));
    mais.replaceWith(campo);
    campo.focus();
  };
  desenhar();
  return h("div", { class: "tags", role: "group", "aria-label": t("Tags") }, chips, mais, sugestoes);
}

/**
 * Acesso pelo celular, do lado do PC:
 * - o diálogo "Celular" (ligar/desligar, endereço e código de pareamento, e os
 *   celulares que ficam conectados, com "Desconectar");
 * - a reação da janela ao que o celular faz: abre o painel de progresso numa
 *   execução pedida por ele e relê a task quando ela muda.
 *
 * O servidor em si é do Rust (src-tauri/src/remoto.rs).
 */

import { recarregarProjeto } from "../acoes/projeto.js";
import { abrirTask, aoSairTask, intervir } from "../acoes/task.js";
import { api, ouvir } from "../api.js";
import { dataCurta, h, porId, trocar } from "../dom.js";
import { definir, estado } from "../estado.js";
import type { AparelhoConectado, EventoRemoto, SituacaoRemoto } from "../tipos.js";
import { avisar, avisarErro } from "./avisos.js";
import { abrirPainel, fecharPainel } from "./execucao.js";
import { t, traduzir } from "../i18n.js";

/** Redesenha o diálogo "Celular", se estiver aberto (um celular conectou ou saiu). */
let atualizarDialogo: (() => void) | null = null;

/** Liga a escuta dos eventos do celular (uma vez, em main.ts). */
export async function iniciarCelular(): Promise<void> {
  await ouvir<EventoRemoto>("remoto", (e) => void reagir(e));
}

async function reagir(e: EventoRemoto): Promise<void> {
  const taskAberta = estado.tela === "task" && estado.visao?.task.id === e.task_id;
  switch (e.tipo) {
    case "inicio":
      definir({ executando: t("{titulo} (pelo celular)", { titulo: traduzir(e.titulo ?? "") }) });
      abrirPainel(t("{titulo} · pelo celular", { titulo: traduzir(e.titulo ?? "") }), estado.visao ? intervir : undefined);
      break;
    case "fim":
      fecharPainel();
      definir({ executando: null }, false);
      if (e.erro) avisar(t("Pelo celular: {erro}", { erro: e.erro }), "erro");
      if (taskAberta && e.task_id) await abrirTask(e.task_id);
      else definir({});
      break;
    case "mudou":
      if (taskAberta && e.task_id) await abrirTask(e.task_id);
      else if (estado.projeto) await recarregarProjeto();
      break;
    case "apagada":
      if (e.task_id) await aoSairTask(e.task_id);
      break;
    case "desligado":
      avisar(t("Acesso pelo celular desligado: muitos códigos errados."), "erro");
      break;
    case "aparelhos":
      atualizarDialogo?.();
      break;
  }
}

/** Abre o diálogo "Celular". */
export function abrirCelular(): void {
  const dialogo = porId<HTMLDialogElement>("dialogo");

  let aparelhos: AparelhoConectado[] = [];
  let situacao: SituacaoRemoto;

  const desenhar = (s: SituacaoRemoto) => {
    situacao = s;
    const agir = async (acao: () => Promise<SituacaoRemoto>) => {
      try {
        desenhar(await acao());
      } catch (erro) {
        avisarErro(erro);
      }
    };
    const desconectar = async (a: AparelhoConectado) => {
      try {
        aparelhos = await api.aparelhosEsquecer(a.id);
        desenhar(situacao);
        avisar(t("{nome} desconectado.", { nome: a.nome }));
      } catch (erro) {
        avisarErro(erro);
      }
    };
    trocar(
      dialogo,
      h(
        "form",
        { method: "dialog" },
        h("h2", null, t("Acesso pelo celular")),
        h(
          "p",
          { class: "suave-texto" },
          t("Controle este Crivo pelo app Android, na mesma rede Wi-Fi. O PC precisa ficar com o app aberto: é ele quem roda o Claude."),
        ),
        s.ligado
          ? h(
              "div",
              { class: "cartao suave conexao-celular" },
              // O jeito rápido: o app do celular lê o QR code e conecta sozinho.
              s.qr ? h("img", { class: "qr", src: s.qr, alt: t("QR code para conectar o celular"), width: 196, height: 196 }) : null,
              h(
                "div",
                { class: "coluna", style: "gap:8px" },
                h("span", { class: "rotulo" }, t("No celular: Ler QR code, ou digite")),
                h("div", { class: "campo" }, h("span", null, t("Endereço")), h("strong", { class: "mono", style: "font-size:20px" }, s.endereco)),
                h("div", { class: "campo" }, h("span", null, t("Código de pareamento")), h("strong", { class: "mono", style: "font-size:28px;letter-spacing:0.08em" }, s.codigo)),
              ),
            )
          : h("p", { class: "vazio" }, s.aviso || t("Desligado.")),
        // Os celulares que marcaram "Manter conectado": entram mesmo com um código novo.
        h(
          "div",
          { class: "aparelhos" },
          h("span", { class: "rotulo" }, t("Celulares que ficam conectados")),
          aparelhos.length
            ? h(
                "ul",
                { class: "lista" },
                ...aparelhos.map((a) =>
                  h(
                    "li",
                    { class: "linha-aparelho" },
                    h(
                      "div",
                      null,
                      h("strong", null, a.nome),
                      h("div", { class: "pequeno-texto" }, t("Conectado em {criado} · último uso {usado}", { criado: dataCurta(a.criado_em), usado: dataCurta(a.usado_em) })),
                    ),
                    h("button", { type: "button", class: "botao secundario pequeno", onclick: () => void desconectar(a) }, t("Desconectar")),
                  ),
                ),
              )
            : h("p", { class: "pequeno-texto" }, t("Nenhum. No celular, marque \"Manter conectado\" ao conectar: ele continua entrando quando o código mudar.")),
        ),
        h(
          "ul",
          { class: "pequeno-texto" },
          h("li", null, t("Só na rede local, em HTTP (sem criptografia): use em redes que você confia.")),
          h("li", null, t("O celular só acessa projetos já abertos neste PC, e nunca as variáveis de ambiente.")),
          h("li", null, t("Na primeira vez, o Firewall do Windows pergunta: permita em redes privadas.")),
          h("li", null, t("10 códigos errados seguidos desligam o acesso. Desligar o app também desliga.")),
        ),
        h(
          "div",
          { class: "botoes", style: "justify-content:flex-end" },
          s.ligado ? h("button", { type: "button", class: "botao secundario", onclick: () => agir(api.remotoLigar) }, t("Gerar outro código")) : null,
          s.ligado
            ? h("button", { type: "button", class: "botao secundario", onclick: () => agir(api.remotoDesligar) }, t("Desligar"))
            : h("button", { type: "button", class: "botao primario", onclick: () => agir(api.remotoLigar) }, t("Ligar")),
          h("button", { type: "submit", class: "botao fantasma" }, t("Fechar")),
        ),
      ),
    );
  };

  // Um celular conectou ou saiu com o diálogo aberto: lê a lista de novo.
  atualizarDialogo = () => {
    if (!dialogo.open) return;
    void api.aparelhosListar().then((lista) => {
      aparelhos = lista;
      desenhar(situacao);
    });
  };
  dialogo.addEventListener("close", () => (atualizarDialogo = null), { once: true });

  Promise.all([api.remotoSituacao(), api.aparelhosListar()])
    .then(([s, lista]) => {
      aparelhos = lista;
      desenhar(s);
      dialogo.showModal();
    })
    .catch(avisarErro);
}

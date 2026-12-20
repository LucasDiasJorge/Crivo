/**
 * Acesso pelo celular, do lado do PC:
 * - o diálogo "Celular" (ligar/desligar, endereço e código de pareamento);
 * - a reação da janela ao que o celular faz: abre o painel de progresso numa
 *   execução pedida por ele e relê a task quando ela muda.
 *
 * O servidor em si é do Rust (src-tauri/src/remoto.rs).
 */

import { abrirTask, recarregarProjeto } from "../acoes.js";
import { aoEventoRemoto, api } from "../api.js";
import { h, porId, trocar } from "../dom.js";
import { definir, estado } from "../estado.js";
import type { EventoRemoto, SituacaoRemoto } from "../tipos.js";
import { avisar, avisarErro } from "./avisos.js";
import { abrirPainel, fecharPainel } from "./execucao.js";

/** Liga a escuta dos eventos do celular (uma vez, em main.ts). */
export async function iniciarCelular(): Promise<void> {
  await aoEventoRemoto((e) => void reagir(e));
}

async function reagir(e: EventoRemoto): Promise<void> {
  const taskAberta = estado.tela === "task" && estado.visao?.task.id === e.task_id;
  switch (e.tipo) {
    case "inicio":
      definir({ executando: `${e.titulo} (pelo celular)` });
      abrirPainel(`${e.titulo} · pelo celular`);
      break;
    case "fim":
      fecharPainel();
      definir({ executando: null }, false);
      if (e.erro) avisar(`Pelo celular: ${e.erro}`, "erro");
      if (taskAberta && e.task_id) await abrirTask(e.task_id);
      else definir({});
      break;
    case "mudou":
      if (taskAberta && e.task_id) await abrirTask(e.task_id);
      else if (estado.projeto) await recarregarProjeto();
      break;
    case "desligado":
      avisar("Acesso pelo celular desligado: muitos códigos errados.", "erro");
      break;
  }
}

/** Abre o diálogo "Celular". */
export function abrirCelular(): void {
  const dialogo = porId<HTMLDialogElement>("dialogo");

  const desenhar = (s: SituacaoRemoto) => {
    const agir = async (acao: () => Promise<SituacaoRemoto>) => {
      try {
        desenhar(await acao());
      } catch (erro) {
        avisarErro(erro);
      }
    };
    trocar(
      dialogo,
      h(
        "form",
        { method: "dialog" },
        h("h2", null, "Acesso pelo celular"),
        h(
          "p",
          { class: "suave-texto" },
          "Controle este Crivo pelo app Android, na mesma rede Wi-Fi. O PC precisa ficar com o app aberto: é ele quem roda o Claude.",
        ),
        s.ligado
          ? h(
              "div",
              { class: "cartao suave conexao-celular" },
              // O jeito rápido: o app do celular lê o QR code e conecta sozinho.
              s.qr ? h("img", { class: "qr", src: s.qr, alt: "QR code para conectar o celular", width: 196, height: 196 }) : null,
              h(
                "div",
                { class: "coluna", style: "gap:8px" },
                h("span", { class: "rotulo" }, "No celular: Ler QR code, ou digite"),
                h("div", { class: "campo" }, h("span", null, "Endereço"), h("strong", { class: "mono", style: "font-size:20px" }, s.endereco)),
                h("div", { class: "campo" }, h("span", null, "Código de pareamento"), h("strong", { class: "mono", style: "font-size:28px;letter-spacing:0.08em" }, s.codigo)),
              ),
            )
          : h("p", { class: "vazio" }, s.aviso || "Desligado."),
        h(
          "ul",
          { class: "pequeno-texto" },
          h("li", null, "Só na rede local, em HTTP (sem criptografia): use em redes que você confia."),
          h("li", null, "O celular só acessa projetos já abertos neste PC, e nunca as variáveis de ambiente."),
          h("li", null, "Na primeira vez, o Firewall do Windows pergunta: permita em redes privadas."),
          h("li", null, "10 códigos errados seguidos desligam o acesso. Desligar o app também desliga."),
        ),
        h(
          "div",
          { class: "botoes", style: "justify-content:flex-end" },
          s.ligado ? h("button", { type: "button", class: "botao secundario", onclick: () => agir(api.remotoLigar) }, "Gerar outro código") : null,
          s.ligado
            ? h("button", { type: "button", class: "botao secundario", onclick: () => agir(api.remotoDesligar) }, "Desligar")
            : h("button", { type: "button", class: "botao primario", onclick: () => agir(api.remotoLigar) }, "Ligar"),
          h("button", { type: "submit", class: "botao fantasma" }, "Fechar"),
        ),
      ),
    );
  };

  api
    .remotoSituacao()
    .then((s) => {
      desenhar(s);
      dialogo.showModal();
    })
    .catch(avisarErro);
}

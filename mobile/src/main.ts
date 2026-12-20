/**
 * Entrada do app do celular: escolhe a tela pelo estado e desenha o topo.
 * Ao abrir, usa a conexão guardada (se houver) e vai direto aos projetos.
 */

import { h, porId, trocar } from "../../src/dom.js";
import { conexaoSalva, esquecer, quandoRecusarCodigo } from "./api.js";
import { sincronizarAparencia } from "./aparencia.js";
import { aoMudar, definir, estado } from "./estado.js";
import { telaConectar, telaProjetos, telaTasks } from "./telas/listas.js";
import { telaTask } from "./telas/task.js";

const topo = porId("topo");
const tela = porId("tela");

function voltar(): void {
  if (estado.tela === "task") definir({ tela: "tasks", visao: null });
  else if (estado.tela === "tasks") definir({ tela: "projetos", projeto: null });
}

function desenhar(): void {
  const titulos = { conectar: "", projetos: "", tasks: estado.projeto?.nome ?? "", task: estado.visao?.task.titulo ?? "" };
  // Nas telas de entrada, a marca (igual à barra de título do PC); dentro, o título.
  const marca = h("div", { class: "marca" }, h("span", { class: "ponto" }), "Crivo");
  trocar(
    topo,
    estado.tela === "task" || estado.tela === "tasks" ? h("button", { class: "voltar", "aria-label": "Voltar", onclick: voltar }, "‹") : null,
    titulos[estado.tela] ? h("h1", null, titulos[estado.tela]) : marca,
    estado.tela !== "conectar"
      ? h(
          "button",
          { class: "botao fantasma pequeno", title: `Conectado a ${estado.endereco}. Toque para trocar de PC.`, "aria-label": "Trocar de PC", onclick: () => void esquecer().then(() => definir({ tela: "conectar" })) },
          h("span", { class: "ponto-conexao" }),
        )
      : null,
  );
  const telas = { conectar: telaConectar, projetos: telaProjetos, tasks: telaTasks, task: telaTask };
  trocar(tela, telas[estado.tela]());
}

aoMudar(desenhar);
// O PC recusou o código guardado: esquece e volta para Conectar (o endereço fica preenchido).
quandoRecusarCodigo(() => {
  if (estado.tela === "conectar") return;
  void esquecer().finally(() => definir({ tela: "conectar", projeto: null, visao: null }));
});
conexaoSalva()
  .then((c) => {
    definir(c ? { tela: "projetos", endereco: c.endereco } : { tela: "conectar" });
    // A aparência do PC pode ter mudado desde a última vez.
    if (c) void sincronizarAparencia();
  })
  .catch(() => definir({ tela: "conectar" }));

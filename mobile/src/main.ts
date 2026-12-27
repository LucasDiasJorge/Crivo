/**
 * Entrada do app do celular: escolhe a tela pelo estado e desenha o topo.
 * Ao abrir, usa a conexão guardada (se houver) e vai direto aos projetos.
 */

import { h, porId, trocar } from "../../src/dom.js";
import { conexaoSalva, contextoWidget, esquecer, quandoRecusarCodigo } from "./api.js";
import { sincronizarAparencia } from "./aparencia.js";
import { aoMudar, definir, estado, type Tela } from "./estado.js";
import { telaConectar } from "./telas/conectar.js";
import { telaProjetos } from "./telas/projetos.js";
import { TelasSobDemanda } from "../../src/telas/sob-demanda.js";
import { avisarErro } from "../../src/componentes/avisos.js";
import { t } from "../../src/i18n.js";

const topo = porId("topo");
const tela = porId("tela");

const telas = new TelasSobDemanda<Tela>({
  conectar: async () => telaConectar,
  projetos: async () => telaProjetos,
  tasks: async () => (await import("./telas/tasks.js")).telaTasks,
  task: async () => (await import("./telas/task.js")).telaTask,
});

function voltar(): void {
  if (estado.tela === "task") definir({ tela: "tasks", visao: null });
  else if (estado.tela === "tasks") definir({ tela: "projetos", projeto: null });
}

function desenhar(): void {
  const titulos = { conectar: "", projetos: "", tasks: estado.projeto?.nome ?? "", task: estado.visao?.task.titulo ?? "" };
  // Nas telas de entrada, a marca (igual à barra de título do PC); dentro, o título.
  const marca = h("div", { class: "marca" }, h("span", { class: "ponto" }), t("Crivo"));
  trocar(
    topo,
    estado.tela === "task" || estado.tela === "tasks" ? h("button", { class: "voltar", "aria-label": t("Voltar"), onclick: voltar }, "‹") : null,
    titulos[estado.tela] ? h("h1", null, titulos[estado.tela]) : marca,
    estado.tela !== "conectar"
      ? h(
          "button",
          { class: "botao fantasma pequeno", title: t("Conectado a {endereco}. Toque para trocar de PC.", { endereco: estado.endereco }), "aria-label": t("Trocar de PC"), onclick: () => void esquecer().then(() => definir({ tela: "conectar" })) },
          h("span", { class: "ponto-conexao" }),
        )
      : null,
  );
  const desenho = telas.pronta(estado.tela);
  if (desenho) trocar(tela, desenho());
  else void telas.trazer(estado.tela).then(desenhar, avisarErro);
}

aoMudar(desenhar);
// Os widgets da tela inicial mostram o projeto e a task abertos aqui.
let contextoAnterior = "";
aoMudar(() => {
  const pasta = estado.projeto?.pasta ?? null;
  const taskId = estado.visao?.task.id ?? null;
  // Sem projeto aberto (voltou à lista), o widget continua no último.
  if (!pasta || `${pasta}|${taskId}` === contextoAnterior) return;
  contextoAnterior = `${pasta}|${taskId}`;
  void contextoWidget(pasta, taskId);
});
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
telas.trazerTodas();

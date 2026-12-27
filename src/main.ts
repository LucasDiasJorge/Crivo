/**
 * Ponto de entrada do front. Carregado pelo index.html (como js/main.js).
 *
 * Faz quatro coisas:
 * 1. liga o evento de progresso do Rust ao painel de execução;
 * 2. desenha a tela de acordo com o estado (e redesenha a cada mudança);
 * 3. mostra a tela inicial;
 * 4. abre o guia do Crivo, na primeira vez.
 *
 * (O tema já foi aplicado antes, por tema-inicial.ts; aqui só passamos a
 * acompanhar a troca de claro/escuro do sistema.)
 *
 * O "roteamento" é só o campo `estado.tela`: sem URL, sem biblioteca.
 */

import { api, ouvir } from "./api.js";
import { iniciarAparencia } from "./componentes/aparencia.js";
import { iniciarAtualizacao } from "./componentes/atualizacao.js";
import { avisarErro } from "./componentes/avisos.js";
import { desenharBarraTitulo, iniciarBarraTitulo } from "./componentes/barra-titulo.js";
import { iniciarCelular } from "./componentes/celular.js";
import { iniciarDiff } from "./componentes/diff.js";
import { adicionarLinha } from "./componentes/execucao.js";
import { iniciarOnboard } from "./componentes/onboard.js";
import { manterTela } from "./componentes/nao-salvo.js";
import { iniciarPrincipais } from "./componentes/principais.js";
import { iniciarLateral } from "./componentes/recolher-lateral.js";
import { h, porId, trocar } from "./dom.js";
import { aoMudar, definir, estado, type Tela } from "./estado.js";
import { anotarLugar } from "./lugares.js";
import { iniciarNavegacao } from "./navegacao.js";
import { iniciarContextoDoWidget } from "./componentes/widget-do-pc.js";
import { iniciarPaleta } from "./componentes/paleta.js";
import { abrirTaskDe } from "./acoes/task.js";
import { iniciarEntrada } from "./componentes/entrada.js";
import { desenharInicio } from "./telas/inicio.js";
import { abasAjustes, desenharLateral } from "./telas/lateral.js";
import { type Desenho, TelasSobDemanda } from "./telas/sob-demanda.js";

const lateral = porId("lateral");
const conteudo = porId("conteudo");
let ultimaTela = "";

/** As telas de Ajustes do projeto ganham as abas no topo da página. */
const comAbas = (desenho: Desenho): Desenho =>
  // Fora da página: quase toda tela dessas busca os dados e a redesenha inteira
  // quando eles chegam, e as abas iriam embora junto.
  () => h("div", null, h("div", { class: "pagina-abas" }, abasAjustes()), desenho());

const telas = new TelasSobDemanda<Tela>({
  inicio: async () => desenharInicio,
  projeto: async () => (await import("./telas/projeto.js")).desenharProjeto,
  biblioteca: async () => (await import("./telas/biblioteca.js")).desenharBiblioteca,
  task: async () => {
    const { desenharTask, iniciarGateEmDia } = await import("./telas/task.js");
    iniciarGateEmDia();
    return desenharTask;
  },
  // Os Ajustes do projeto
  equipe: async () => comAbas((await import("./telas/equipe.js")).desenharEquipe),
  agente: async () => comAbas((await import("./telas/agente.js")).desenharAgente),
  constituicao: async () => comAbas((await import("./telas/constituicao.js")).desenharConstituicao),
  ambiente: async () => comAbas((await import("./telas/ambiente.js")).desenharAmbiente),
  integracoes: async () => comAbas((await import("./telas/integracoes.js")).desenharIntegracoes),
  analises: async () => comAbas((await import("./telas/analises.js")).desenharAnalises),
});

function desenhar(): void {
  desenharBarraTitulo();
  desenharLateral(lateral);
  const desenho = telas.pronta(estado.tela);
  if (!desenho) return void telas.trazer(estado.tela).then(desenhar, avisarErro);

  // Mesma tela (ex.: a task foi atualizada): mantém a rolagem onde estava.
  const chave = `${estado.tela}:${estado.projeto?.pasta ?? ""}:${estado.visao?.task.id ?? estado.agente ?? ""}`;
  // E, se você digitou algo que ainda não salvou, ela fica como está.
  if (chave === ultimaTela && manterTela(conteudo)) return;
  const rolagem = chave === ultimaTela ? conteudo.scrollTop : 0;
  ultimaTela = chave;
  trocar(conteudo, desenho());
  conteudo.scrollTop = rolagem;
}

// Primeiro anota o lugar (voltar/avançar), depois desenha (os botões ‹ › já veem a pilha nova).
aoMudar(anotarLugar);
aoMudar(desenhar);
iniciarNavegacao();
iniciarPrincipais();
iniciarLateral();
iniciarDiff();
// Conectado a outro PC? A barra de título e o Início mostram; conectar ou
// desconectar recarrega a página (tudo passa a vir do outro lado).
api.outroPcSituacao().then((outroPc) => definir({ outroPc }), () => {});
void ouvir("outro-pc", () => location.reload());
// O widget mostra o projeto e a task daqui; o "Abrir no Crivo" dele abre a task aqui.
void iniciarContextoDoWidget(abrirTaskDe);
iniciarPaleta();
void ouvir<{ linha: string }>("progresso", (p) => adicionarLinha(p.linha));
void iniciarAparencia();
void iniciarCelular();
void iniciarEntrada();
void iniciarBarraTitulo();
desenhar();
iniciarOnboard();
iniciarAtualizacao();
telas.trazerTodas();

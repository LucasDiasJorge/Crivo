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
import { desenharBarraTitulo, iniciarBarraTitulo } from "./componentes/barra-titulo.js";
import { iniciarCelular } from "./componentes/celular.js";
import { iniciarDiff } from "./componentes/diff.js";
import { adicionarLinha } from "./componentes/execucao.js";
import { iniciarOnboard } from "./componentes/onboard.js";
import { manterTela } from "./componentes/nao-salvo.js";
import { iniciarPrincipais } from "./componentes/principais.js";
import { iniciarLateral } from "./componentes/recolher-lateral.js";
import { h, porId, trocar } from "./dom.js";
import { aoMudar, definir, estado } from "./estado.js";
import { anotarLugar, iniciarNavegacao } from "./navegacao.js";
import { iniciarContextoDoWidget } from "./componentes/widget-do-pc.js";
import { iniciarPaleta } from "./componentes/paleta.js";
import { abrirTaskDe } from "./acoes/task.js";
import { desenharAmbiente } from "./telas/ambiente.js";
import { desenharBiblioteca } from "./telas/biblioteca.js";
import { desenharConstituicao } from "./telas/constituicao.js";
import { desenharEquipe } from "./telas/equipe.js";
import { desenharIntegracoes, iniciarEntrada } from "./telas/integracoes.js";
import { desenharAnalises } from "./telas/analises.js";
import { desenharAgente } from "./telas/agente.js";
import { desenharInicio } from "./telas/inicio.js";
import { abasAjustes, desenharLateral } from "./telas/lateral.js";
import { desenharProjeto } from "./telas/projeto.js";
import { desenharTask, iniciarGateEmDia } from "./telas/task.js";

const lateral = porId("lateral");
const conteudo = porId("conteudo");
let ultimaTela = "";

function desenhar(): void {
  desenharBarraTitulo();
  desenharLateral(lateral);

  // Mesma tela (ex.: a task foi atualizada): mantém a rolagem onde estava.
  const chave = `${estado.tela}:${estado.projeto?.pasta ?? ""}:${estado.visao?.task.id ?? estado.agente ?? ""}`;
  // E, se você digitou algo que ainda não salvou, ela fica como está.
  if (chave === ultimaTela && manterTela(conteudo)) return;
  const rolagem = chave === ultimaTela ? conteudo.scrollTop : 0;
  ultimaTela = chave;

  switch (estado.tela) {
    case "inicio":
      trocar(conteudo, desenharInicio());
      break;
    case "projeto":
      trocar(conteudo, desenharProjeto());
      break;
    case "equipe":
      trocar(conteudo, comAbas(desenharEquipe()));
      break;
    case "agente":
      trocar(conteudo, comAbas(desenharAgente()));
      break;
    case "biblioteca":
      trocar(conteudo, desenharBiblioteca());
      break;
    case "analises":
      trocar(conteudo, comAbas(desenharAnalises()));
      break;
    case "integracoes":
      trocar(conteudo, comAbas(desenharIntegracoes()));
      break;
    case "constituicao":
      trocar(conteudo, comAbas(desenharConstituicao()));
      break;
    case "ambiente":
      trocar(conteudo, comAbas(desenharAmbiente()));
      break;
    case "task":
      trocar(conteudo, desenharTask());
      break;
  }
  conteudo.scrollTop = rolagem;
}

/** As telas de Ajustes do projeto ganham as abas no topo da página. */
function comAbas(pagina: HTMLElement): HTMLElement {
  // Fora da `pagina`: quase toda tela dessas busca os dados e redesenha a página
  // inteira quando eles chegam, e as abas iriam embora junto.
  return h("div", null, h("div", { class: "pagina-abas" }, abasAjustes()), pagina);
}

// Primeiro anota o lugar (voltar/avançar), depois desenha (os botões ‹ › já veem a pilha nova).
aoMudar(anotarLugar);
aoMudar(desenhar);
iniciarNavegacao();
iniciarPrincipais();
iniciarLateral();
iniciarDiff();
iniciarGateEmDia();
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

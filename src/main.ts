/**
 * Ponto de entrada do front. Carregado pelo index.html (como js/main.js).
 *
 * Faz três coisas:
 * 1. liga o evento de progresso do Rust ao painel de execução;
 * 2. desenha a tela de acordo com o estado (e redesenha a cada mudança);
 * 3. mostra a tela inicial.
 *
 * (O tema já foi aplicado antes, por tema-inicial.ts; aqui só passamos a
 * acompanhar a troca de claro/escuro do sistema.)
 *
 * O "roteamento" é só o campo `estado.tela`: sem URL, sem biblioteca.
 */

import { aoProgresso } from "./api.js";
import { iniciarAparencia } from "./componentes/aparencia.js";
import { desenharBarraTitulo, iniciarBarraTitulo } from "./componentes/barra-titulo.js";
import { iniciarCelular } from "./componentes/celular.js";
import { adicionarLinha } from "./componentes/execucao.js";
import { porId, trocar } from "./dom.js";
import { aoMudar, estado } from "./estado.js";
import { desenharAmbiente } from "./telas/ambiente.js";
import { desenharBiblioteca } from "./telas/biblioteca.js";
import { desenharConstituicao } from "./telas/constituicao.js";
import { desenharEquipe } from "./telas/equipe.js";
import { desenharIntegracoes, iniciarEntrada } from "./telas/integracoes.js";
import { desenharAnalises } from "./telas/analises.js";
import { desenharFuncionario } from "./telas/funcionario.js";
import { desenharInicio } from "./telas/inicio.js";
import { abasAjustes, desenharLateral } from "./telas/lateral.js";
import { desenharProjeto } from "./telas/projeto.js";
import { desenharTask } from "./telas/task.js";

const lateral = porId("lateral");
const conteudo = porId("conteudo");
let ultimaTela = "";

function desenhar(): void {
  desenharBarraTitulo();
  trocar(lateral, desenharLateral());

  // Mesma tela (ex.: a task foi atualizada): mantém a rolagem onde estava.
  const chave = `${estado.tela}:${estado.visao?.task.id ?? estado.funcionario ?? ""}`;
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
    case "funcionario":
      trocar(conteudo, comAbas(desenharFuncionario()));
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
  pagina.prepend(abasAjustes());
  return pagina;
}

aoMudar(desenhar);
void aoProgresso(adicionarLinha);
void iniciarAparencia();
void iniciarCelular();
void iniciarEntrada();
void iniciarBarraTitulo();
desenhar();

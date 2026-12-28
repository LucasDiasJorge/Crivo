/**
 * O guia do Crivo (onboard): um diálogo em passos que apresenta o app e tudo o
 * que ele faz. Abre sozinho na primeira vez e, depois, pelo ícone de
 * interrogação no pé da barra lateral.
 *
 * REGRA DO PROJETO: toda funcionalidade nova entra aqui, na mesma entrega, como
 * um item em `PASSOS` (veja CLAUDE.md). Se ela mudar ou sair do app, o item
 * muda ou sai junto.
 *
 * Para acrescentar uma:
 * 1. ponha `{ nome: t("…"), texto: t("…") }` no passo do assunto dela (ou crie
 *    um passo, se for um assunto novo): uma ou duas frases, dizendo o que
 *    resolve e onde fica na tela;
 * 2. rode `npm run i18n` e traduza as frases em ui/i18n/ (en, es, de).
 */

import { h, porId, trocar } from "../dom.js";
import { t } from "../i18n.js";
import { IDIOMAS, idiomaEscolhido, mudarIdioma } from "./aparencia.js";

interface Funcionalidade {
  nome: string;
  texto: string;
}

interface Passo {
  titulo: string;
  texto: string;
  itens: ReadonlyArray<Funcionalidade>;
}

const PASSOS: ReadonlyArray<Passo> = [
  {
    titulo: t("Bem-vindo ao Crivo"),
    texto: t("O Crivo conduz cada entrega feita com IA: spec primeiro, um gate de qualidade por etapa e prova no fim. Quem decide é você."),
    itens: [
      { nome: t("Antes de começar"), texto: t("Instale o Claude Code e faça login nele. É ele que lê e edita o código; o Crivo organiza o trabalho em volta.") },
      { nome: t("Abra um projeto"), texto: t("Em Abrir projeto, escolha a pasta do código. O Crivo mostra o que vai criar nela e espera o seu clique.") },
      { nome: t("Crie a primeira task"), texto: t("Com o projeto preparado, use o + ao lado de Tasks, na barra lateral. Cada task é uma entrega.") },
    ],
  },
  {
    titulo: t("O fluxo de uma task"),
    texto: t("Especificar, Planejar, Implementar, Revisar, QA e Concluída. Cada etapa só termina quando o gate dela passa."),
    itens: [
      { nome: t("Visão geral"), texto: t("O resumo do projeto: as tasks em andamento, as perguntas esperando você e o custo. Cada linha mostra em que etapa a task está e quanto ela custou, e um clique nela abre a task.") },
      { nome: t("Perguntas sobre o escopo"), texto: t("Em Especificar, o Entrevistador pergunta o que falta decidir antes da spec. Os outros agentes também perguntam em vez de supor: escolha uma resposta, escreva a sua ou deixe com o agente, no cartão logo abaixo das etapas.") },
      { nome: t("A branch já tem código?"), texto: t("Se você começou o código antes da task, a faixa abaixo das etapas mostra Atualizar pelo código. Um pedido só lê o diff da branch e propõe a spec, o plano e o que falta em cada critério. Ao aplicar, a task vai para Implementar.") },
      { nome: t("Task pequena"), texto: t("Para um ajuste de poucas linhas, escolha Pequena ao criar a task, ou marque Task pequena em Especificar: um critério basta e ela pula o Planejar. A revisão e o QA continuam.") },
      { nome: t("Tipo da task"), texto: t("Bug, tela, endpoint ou refatoração: escolha ao criar a task ou em Especificar. A spec já vem com as seções certas, e o Especificador cobra as provas daquele tipo.") },
      { nome: t("Dividir uma task grande"), texto: t("No cartão dos critérios, em Especificar, Dividir a task reparte os critérios em tasks menores, em ordem. Uma parte só vai para o código quando a anterior termina.") },
      { nome: t("Gates"), texto: t("Checagens locais, que não gastam token. Dá para pular um gate, mas com uma justificativa, que fica no histórico.") },
      { nome: t("Testes sempre em dia"), texto: t("O app roda os testes do projeto depois de cada trabalho do Desenvolvedor, sem gastar tokens. Se o código mudar depois, o gate diz quais arquivos e pede para rodar de novo, no cartão Verificação.") },
      { nome: t("Lint e tipos antes do Revisor"), texto: t("Em Equipe, Checagens antes do Revisor: o lint, os tipos e a formatação rodam junto dos testes. O que eles pegam nem chega ao Revisor, que custa tokens.") },
      { nome: t("Migração e contrato da API"), texto: t("O gate avisa sozinho quando uma migração apaga dados. Com o arquivo OpenAPI preenchido em Equipe, também trava se a mudança quebrar quem usa a API.") },
      { nome: t("Spec sem sintaxe"), texto: t("Escreva direto no documento formatado, sem lidar com a sintaxe do Markdown. + Critério e + Pergunta põem o item no lugar certo, e tudo salva sozinho.") },
      { nome: t("Critério em campos"), texto: t("No cartão dos critérios, em Especificar, preencha dado, quando e então, e diga como provar: comando, HTTP, tela ou Playwright. O QA segue a prova que você escolheu.") },
      { nome: t("Correção em um botão"), texto: t("Teste falhou, achado aceito ou critério reprovado: o Desenvolvedor recebe só o que precisa corrigir.") },
      { nome: t("Voltar atrás"), texto: t("Não gostou do que o Desenvolvedor fez? Em Implementar, Revisar e QA, Desfazer devolve os arquivos ao que eram antes da última execução, sem mexer no seu Git. Se você editou algum deles depois, nada muda. Dá para refazer.") },
      { nome: t("Tabela de evidências"), texto: t("Na etapa QA, cada critério de aceite é uma linha: o resultado, a evidência e como rodar aquele teste. Copiar tabela leva tudo para o PR.") },
      { nome: t("Scripts do QA"), texto: t("O QA escreve um script para cada critério, e o app roda cada um duas vezes. Rodar, na linha do critério, repete só o dele; Rodar os scripts de novo confere todos depois de uma correção, sem gastar tokens.") },
      { nome: t("Testes do QA no projeto"), texto: t("Na etapa Concluída, Levar para o projeto copia os scripts que passaram para a pasta de testes, com o comando que roda todos.") },
      { nome: t("Scripts sob medida"), texto: t("Na etapa Concluída, peça um script ao Roteirista: um insert de configuração, um ajuste no banco. Você preenche os argumentos, simula para ver o que ele faria e só então roda.") },
      { nome: t("Tags"), texto: t("No topo da task, + tag cria as suas categorias. Na Visão geral, clique em uma para ver só as tasks dela.") },
      { nome: t("Excluir uma task"), texto: t("Na Visão geral, passe o mouse na task e clique na lixeira ao lado dela. Apaga tudo o que é dela, depois de confirmar. O código do projeto fica como está.") },
      { nome: t("Mudanças no código"), texto: t("Em Implementar e Revisar, a lista dos arquivos que o Desenvolvedor mudou, com as linhas que entraram e saíram. Clique em um para abrir o diff dele. O que já estava mudado na pasta fica recolhido.") },
      { nome: t("Diff do código"), texto: t("Em teste: o ícone de + e −, no alto à direita, abre um painel com tudo o que mudou, no editor do VS Code. Arraste a borda para mudar a largura.") },
      { nome: t("Ir para qualquer lugar"), texto: t("Aperte Ctrl+K, ou clique no campo no centro do topo, e escreva um pedaço do nome: a lista leva a qualquer task, projeto, workspace ou ação. Um projeto também aparece pelo workspace e pelo papel dele, e uma task, pelas tags.") },
      { nome: t("Voltar sem se perder"), texto: t("Clique em uma etapa que já passou para rever ou trazer a task de volta. As setas ‹ › da barra de título funcionam como em um navegador. Clicar em Crivo, no topo, leva ao Início.") },
    ],
  },
  {
    titulo: t("Você no controle"),
    texto: t("O plano muda, um ambiente cai, a IA erra. A faixa no topo da task e os botões de cada item existem para isso."),
    itens: [
      { nome: t("Intervir"), texto: t("Escreva o que mudou. Se um agente estiver rodando, ele para e recomeça já com a mudança.") },
      { nome: t("Seguir sozinho"), texto: t("No pé da task, o Crivo faz os próximos passos enquanto os gates passam e para no que é seu: uma pergunta, o plano, um achado. Nunca conclui a task.") },
      { nome: t("Continuar de onde parou"), texto: t("Parou um agente ou a luz caiu? A faixa abaixo das etapas mostra até onde ele foi. Continuar segue dali, sem pagar tudo de novo.") },
      { nome: t("Queda de rede ou limite de uso"), texto: t("O app espera e tenta de novo sozinho, até duas vezes. O número fica em Equipe, em Gasto e quedas.") },
      { nome: t("Teto de gasto"), texto: t("Vem desligado. Em Equipe, diga quanto cada task pode gastar: no teto, os agentes param, e a task pergunta se você libera mais.") },
      { nome: t("Reiniciar uma etapa ou a task"), texto: t("No pé da task, Reiniciar… recomeça de uma etapa ou do zero, e pode devolver o código ao que era antes do Desenvolvedor. Dá para desfazer enquanto a task não andar.") },
      { nome: t("Pendências"), texto: t("O que depende de fora vira uma pendência e deixa de travar o gate, até você resolver.") },
      { nome: t("Achados da revisão"), texto: t("Aceite com uma dica, marque que já corrigiu, diga que não procede ou adie.") },
      { nome: t("Critérios do QA"), texto: t("Na tabela do QA, marque ✓ passou, ! com ressalva ou ✕ não passou, sempre com a sua evidência: por cima do QA ou sem ele. No que não passou, dê uma dica para a correção ou adie.") },
      { nome: t("O QA do time rejeitou"), texto: t("Nas etapas QA e Concluída, O QA rejeitou… registra o que voltou e qual critério falhou. A task volta para o QA, e o Desenvolvedor corrige a partir do relato.") },
      { nome: t("Aprenda com a IA"), texto: t("Em cada etapa, o cartão Raciocínio e solução da IA começa com uma pergunta, para você pensar antes. Depois ele mostra o caminho, o que ela deixou de lado e o que estudar.") },
    ],
  },
  {
    titulo: t("A equipe e as regras"),
    texto: t("Cada agente de IA tem um papel fechado e só as ferramentas dele. Tudo fica em Ajustes do projeto."),
    itens: [
      { nome: t("Equipe"), texto: t("Escolha a ferramenta (Claude Code ou Copilot), o modelo e o esforço de cada agente, ou de todos de uma vez.") },
      { nome: t("Um modelo por trabalho"), texto: t("No cartão do Desenvolvedor e no do QA, em Equipe, escolha um modelo menor só para corrigir ou testar de novo.") },
      { nome: t("Constituição"), texto: t("As regras que todos cumprem e os arquivos que ninguém pode tocar. O gate confere.") },
      { nome: t("Erro repetido vira regra"), texto: t("Quando o Revisor aponta o mesmo tipo de erro em três tasks, o Crivo sugere um artigo para a Constituição, em Revisar e na tela Constituição. Aceite com um clique, e todo agente passa a seguir a regra.") },
      { nome: t("Anexos da Constituição"), texto: t("Em Constituição, anexe texto, PDF ou imagem (um padrão de API, um guia). Cada agente lê o que tiver a ver com a task.") },
      { nome: t("Regras de cada agente"), texto: t("Em Equipe, Abrir mostra os artigos e os conceitos só dele, a skill e a prévia do prompt.") },
      { nome: t("Biblioteca de conceitos"), texto: t("O que você estuda, escrito como instrução curta. Abra um conceito para ler e clique nos agentes que devem aplicá-lo. É o ícone de livro, no pé da barra lateral.") },
      { nome: t("Pacote inicial de conceitos"), texto: t("Na Biblioteca, um botão dá a cada agente até três conceitos prontos para o papel dele, como concorrência para o Revisor. Você edita ou tira quando quiser.") },
    ],
  },
  {
    titulo: t("O seu projeto"),
    texto: t("O que a IA precisa saber para trabalhar de verdade no seu código. Também em Ajustes do projeto."),
    itens: [
      { nome: t("Ambiente e dados"), texto: t("Variáveis e dados de teste. Os valores nunca vão para o prompt nem para o Git, e os segredos voltam mascarados.") },
      { nome: t("QA com o projeto rodando"), texto: t("Em Equipe, diga o comando e o endereço: o app sobe o projeto antes do QA e pode dar um navegador isolado a ele, com o Claude Code ou com o Copilot CLI.") },
      { nome: t("Jira e GitHub"), texto: t("Os itens do quadro e as issues chegam à Entrada, na Visão geral, e viram task com um clique, com as etiquetas como tags. O campo no topo dela procura em todas as tasks do Jira e issues do repositório, pelo título ou pela chave, sem mexer na JQL. O Crivo só lê.") },
      { nome: t("Anexos do Jira e do GitHub"), texto: t("Uma task criada pela Entrada traz sozinha as imagens, os PDFs e os outros arquivos do item. Eles ficam em Anexos, no alto da task: você abre, e os agentes leem os que ajudam.") },
      { nome: t("Harness e regras"), texto: t("Dois agentes olham o projeto inteiro: um prepara o CLAUDE.md e as permissões; o outro desenha os fluxos e as regras de negócio.") },
      { nome: t("Branches principais em dia"), texto: t("À direita da barra de título, um ponto verde, amarelo ou vermelho e um texto curto resumem os repositórios do projeto ou do workspace, até os que estão em subpastas. Clique para ver cada um e atualizar um ou todos. Conflito é desfeito e avisado, e nada é enviado ao remoto.") },
      { nome: t("Vários projetos na mesma task"), texto: t("Na task, inclua outro projeto (a API e o app, por exemplo). O plano, a revisão e os testes passam a olhar os dois.") },
      { nome: t("A branch da task"), texto: t("No topo da task, Criar branch cria uma com o nome dela, a partir da principal ou da sua. O commit continua com você.") },
      { nome: t("Uma cópia do código por task"), texto: t("Em Criar branch, escolha a cópia: a task trabalha numa pasta ao lado do projeto, e a sua fica livre para outra. No fim, tire a cópia no mesmo lugar.") },
    ],
  },
  {
    titulo: t("Workspaces"),
    texto: t("Projetos que andam juntos, sob um escopo só, como nos workspaces do VS Code."),
    itens: [
      { nome: t("Abra, crie ou importe"), texto: t("Em Abrir workspace, no Início, escolha um que já existe, crie outro com os projetos que quiser ou importe um .code-workspace do VS Code. As pastas dos projetos não mudam.") },
      { nome: t("Tasks do workspace"), texto: t("Nascem com todos os projetos dele, e você desmarca os que a task não toca. O plano, os testes, a revisão e o QA olham cada um.") },
      { nome: t("Memória em comum"), texto: t("As decisões, os aprendizados e a Constituição do workspace valem também nas tasks de cada projeto. No fim da task, você escolhe onde gravar.") },
      { nome: t("Ir de um para o outro"), texto: t("Na barra lateral, o workspace lista os projetos dele, e cada projeto tem um atalho de volta. Na Visão geral, o menu ⋯ tem Abrir no VS Code, que abre todos juntos.") },
    ],
  },
  {
    titulo: t("Memória, histórico e custo"),
    texto: t("O que o projeto aprende fica com você, em arquivos simples, na pasta .memoria do projeto."),
    itens: [
      { nome: t("Memória sob controle"), texto: t("Decisões e aprendizados só são gravados no fim da task, se você pedir. A pasta .memoria fica fora do Git.") },
      { nome: t("Cópia de segurança"), texto: t("No fim da Visão geral, escolha uma pasta e o Crivo guarda nela uma cópia da .memoria por dia, sem as variáveis de ambiente. Dá para restaurar ali mesmo.") },
      { nome: t("Histórico completo"), texto: t("Na etapa Concluída, um cartão que começa fechado: tudo o que aconteceu na task, com cada execução de IA e o custo dela, filtros e tela cheia.") },
      { nome: t("Custo à vista"), texto: t("Cada task mostra quanto ela gastou, na lista da Visão geral e no topo dela. O Copilot não informa o custo, e o app avisa quando falta a parte dele. Pare quando quiser, em Parar, ou defina um teto por task em Equipe.") },
    ],
  },
  {
    titulo: t("Fora da janela"),
    texto: t("Acompanhe e conduza as tasks sem estar na frente do Crivo. O trabalho continua no PC."),
    itens: [
      { nome: t("Avisos do Windows"), texto: t("Quando um agente termina, falha ou faz uma pergunta e você está em outra janela, o Windows avisa. Clique no aviso para voltar ao Crivo.") },
      { nome: t("Slack ou Teams"), texto: t("Em Jira e GitHub, nos Ajustes, cole o endereço de um webhook: o canal recebe um aviso quando um agente pergunta, falha ou termina. Vai só o título da task, sem código.") },
      { nome: t("Celular"), texto: t("No Android, no mesmo Wi-Fi e com a mesma versão do Crivo, leia o QR code e faça quase tudo o que faz aqui. O app também tem widgets para a tela inicial.") },
      { nome: t("Notificações no celular"), texto: t("No app do Android, ligue Avisar neste celular na lista de projetos. Ele avisa quando um agente termina, falha ou pergunta, mesmo com o app fechado.") },
      { nome: t("Widget"), texto: t("Uma janelinha na área de trabalho com a task atual, a etapa e o botão de avançar. Enquanto um agente trabalha, ela mostra o que ele está pensando, ao vivo. O ícone no pé da barra lateral mostra e esconde.") },
      { nome: t("Controlar outro PC"), texto: t("Na tela inicial, use este Crivo como controle remoto de outro, na mesma rede e na mesma versão.") },
    ],
  },
  {
    titulo: t("Do seu jeito"),
    texto: t("Os últimos ajustes ficam no pé da barra lateral."),
    itens: [
      { nome: t("Aparência"), texto: t("Quatro temas, no claro, no escuro ou seguindo o sistema. É o ícone de meia-lua. No Mínimo Plus, preto e branco, só os estados têm cor: verde, amarelo e vermelho.") },
      { nome: t("Minimizar a barra lateral"), texto: t("O botão ao lado de Crivo, no topo, ou Ctrl+B. Ela vira uma coluna de ícones e sobra tela para a task; o mesmo botão expande de volta.") },
      { nome: t("Idioma"), texto: t("Português, inglês, espanhol ou alemão, na tela e nas respostas dos agentes. Também em Aparência.") },
      { nome: t("Saudação do Início"), texto: t("O Início chama você pelo nome do usuário do sistema, e a frase muda com a hora do dia.") },
      { nome: t("Versão instalada"), texto: t("O número da versão do Crivo fica no pé da barra lateral, à direita. Clique nele para procurar atualização na hora.") },
      { nome: t("Versão nova"), texto: t("Quando sai uma versão nova, um aviso aparece no pé da barra lateral. No Windows, o botão Atualizar baixa o instalador, confere e abre.") },
      { nome: t("Este guia"), texto: t("Volte a ele quando quiser, no ícone de interrogação. As funcionalidades novas entram aqui.") },
    ],
  },
];

/**
 * Marca, no localStorage da janela, que o guia já foi visto. Fica fora do Rust
 * de propósito: é só da tela e, se sumir, o pior que acontece é o guia abrir de novo.
 */
const CHAVE_VISTO = "crivo-onboard-visto";

function jaViu(): boolean {
  try {
    return localStorage.getItem(CHAVE_VISTO) !== null;
  } catch {
    return true; // Sem localStorage não dá para lembrar: melhor não abrir toda vez.
  }
}

function lembrar(visto: boolean): void {
  try {
    if (visto) localStorage.setItem(CHAVE_VISTO, "1");
    else localStorage.removeItem(CHAVE_VISTO);
  } catch {
    // Sem localStorage: o guia continua disponível pelo ícone.
  }
}

/** Chamado uma vez, no main.ts: abre o guia na primeira vez que o app é usado. */
export function iniciarOnboard(): void {
  if (!jaViu()) abrirOnboard();
}

/** Abre o guia no primeiro passo. */
export function abrirOnboard(): void {
  const dialogo = porId<HTMLDialogElement>("dialogo");
  let atual = 0;

  const ir = (passo: number): void => {
    atual = passo;
    desenhar();
  };

  const desenhar = (): void => {
    const passo = PASSOS[atual];
    const ultimo = atual === PASSOS.length - 1;
    const principal = h(
      "button",
      { type: "button", class: "botao primario", onclick: () => (ultimo ? dialogo.close() : ir(atual + 1)) },
      ultimo ? t("Começar a usar") : t("Próximo"),
    );
    trocar(
      dialogo,
      h(
        "div",
        { class: "onboard" },
        h("span", { class: "rotulo" }, t("Guia do Crivo · {n} de {total}", { n: atual + 1, total: PASSOS.length })),
        h("h2", { id: "onboard-titulo" }, passo.titulo),
        h("p", { class: "suave-texto" }, passo.texto),
        atual === 0 ? escolhaDeIdioma() : null,
        h("ul", { class: "onboard-itens" }, passo.itens.map((item) => h("li", null, h("strong", null, item.nome), h("span", null, item.texto)))),
        h(
          "div",
          { class: "onboard-rodape" },
          h(
            "div",
            { class: "onboard-passos" },
            PASSOS.map((p, i) =>
              h("button", {
                type: "button",
                class: i === atual ? "atual" : "",
                title: p.titulo,
                "aria-label": p.titulo,
                "aria-current": i === atual ? "step" : null,
                onclick: () => ir(i),
              }),
            ),
          ),
          h(
            "div",
            { class: "botoes" },
            ultimo ? null : h("button", { type: "button", class: "botao fantasma", onclick: () => dialogo.close() }, t("Pular o guia")),
            atual > 0 ? h("button", { type: "button", class: "botao secundario", onclick: () => ir(atual - 1) }, t("Anterior")) : null,
            principal,
          ),
        ),
      ),
    );
    principal.focus();
  };

  dialogo.setAttribute("aria-labelledby", "onboard-titulo");
  // Vale para "Pular", "Começar a usar" e Esc. Trocar o idioma recarrega a
  // página sem passar por aqui: o guia reabre, já no idioma escolhido.
  dialogo.addEventListener(
    "close",
    () => {
      dialogo.removeAttribute("aria-labelledby");
      lembrar(true);
    },
    { once: true },
  );
  dialogo.showModal();
  desenhar();
}

/** No primeiro passo: quem não lê português troca o idioma sem procurar a Aparência. */
function escolhaDeIdioma(): HTMLElement {
  return h(
    "div",
    { class: "segmentado", role: "group", "aria-label": t("Idioma") },
    IDIOMAS.map(([id, nome]) =>
      h(
        "button",
        {
          type: "button",
          class: idiomaEscolhido() === id ? "escolhido" : "",
          onclick: () => {
            if (idiomaEscolhido() === id) return;
            lembrar(false); // a página recarrega: o guia abre de novo, traduzido
            void mudarIdioma(id);
          },
        },
        nome,
      ),
    ),
  );
}

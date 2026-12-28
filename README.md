# Crivo

App de mesa para **padronizar entregas** com IA: spec primeiro (SDD), um **gate de qualidade** em cada etapa, um **QA** que escreve um script de teste determinístico para cada critério de aceite, com a **tabela de evidências** no fim, e um **code review** que lê o diff contra as regras e as decisões do seu projeto.

Ele foi feito para resolver, de propósito, três problemas comuns de quem desenvolve com IA:

| Problema | Como o Crivo resolve |
|---|---|
| Gasto alto de tokens | Sem chat longo: cada agente roda uma vez, com o contexto mínimo montado pelo app, só as ferramentas do papel, sem MCP (a única exceção é o navegador do QA, se você ligar), e o custo de cada execução à vista |
| Documentação demais | Por task, **dois arquivos**: `spec.md` (seu) e `estado.json` (do app). Os agentes respondem em JSON por schema; nenhum gera `.md` |
| AI slop atrapalhando decisões | Papéis fechados, regras anti-ruído em todo prompt, achado de revisão só com **cenário de falha**, e nada muda sem o seu clique (propostas são aplicadas ou descartadas por você) |

**Não é um Claude Code 2.0.** Quem edita código é o Claude Code (o CLI), chamado em modo não interativo. O Crivo é o processo em volta dele: o que fazer, em que ordem, com que prova.

**Stack:** Tauri 2 · Rust (backend) · HTML + CSS + TypeScript puros (sem framework, sem bundler).

> Mapa completo do código, arquivo por arquivo: abra [`docs/analise.html`](docs/analise.html) no navegador.

## Baixar

Na [última release](https://github.com/LucasDiasJorge/crivo/releases/latest):

| Arquivo | Para | Observação |
|---|---|---|
| `Crivo_2.2.0_x64-setup.exe` | Windows 10/11 | Instala só para o seu usuário, sem pedir administrador. O instalador não é assinado: o SmartScreen avisa ("Mais informações" › "Executar assim mesmo"). Precisa do [Claude Code](https://docs.claude.com/en/docs/claude-code) 2.1.38 ou mais novo (`claude --version`), instalado e logado |
| `Crivo_2.2.0_android.apk` | Android 7+ | O controle remoto do Crivo do PC, no mesmo Wi-Fi, com notificações e três widgets para a tela inicial. É um APK de depuração: instale permitindo "fontes desconhecidas" |

No Windows, o Crivo **avisa quando sai uma versão nova**, no pé da barra lateral. **Atualizar** baixa o instalador da release, confere o hash com o `SHA256SUMS.txt`, fecha o app e abre a instalação; **Ver o que mudou** abre a página da release. Ele confere ao abrir e a cada hora, consultando a API pública do GitHub; clicar no **número da versão**, no mesmo pé, à direita, confere na hora e mostra o erro, se houver. O aviso vale para quem instalou uma versão que já o tem, e o app do Android não o mostra.

## Publicar uma versão

1. Suba a versão nos arquivos do PC, do celular e do npm e na tabela acima. `node scripts/release.mjs versao` diz se faltou algum.
2. Escreva as novidades em `docs/notas/X.Y.Z.md` e leve tudo para a `main`.
3. No GitHub, abra **Actions › Publicar release › Run workflow**. Ele gera o instalador e o APK, calcula os hashes e cria a tag e a release `vX.Y.Z`. Marque **rascunho** para testar os arquivos antes de publicar.

O aviso de versão nova depende desse formato: a tag `vX.Y.Z`, o `Crivo_X.Y.Z_x64-setup.exe` e o `SHA256SUMS.txt`. Sem os dois arquivos, o botão só leva à página da release.

**Assinatura do APK (uma vez só):** o Android só atualiza por cima se a assinatura for a mesma. Guarde a chave do seu PC no segredo `CHAVE_ANDROID` do repositório (**Settings › Secrets and variables › Actions**). Este comando a copia; cole direto no campo do segredo:

```powershell
[Convert]::ToBase64String([IO.File]::ReadAllBytes("$env:USERPROFILE\.android\debug.keystore")) | Set-Clipboard
```

Sem o segredo, cada APK sai com uma chave nova, e as notas da release avisam que é preciso desinstalar o anterior.

## Telas

Os prints usam um projeto de exemplo (uma lojinha), com tasks em etapas diferentes.

### Desktop

| | |
|---|---|
| ![Task no QA](docs/prints/desktop-qa.png) | ![Tabela de evidências](docs/prints/desktop-evidencias.png) |
| **Task no QA.** A faixa de pendências e intervenções, a tabela dos critérios e, embaixo, o agente da etapa e o gate (com "Não travar…" em cada checagem que trava) | **Critérios de aceite.** O resultado (✓ passou, ! com ressalva, ✕ não passou), a evidência e como rodar cada teste; no que não passou, a dica para a correção e "Adiar…" |
| ![Code review](docs/prints/desktop-revisao.png) | ![Ajustes do projeto](docs/prints/desktop-ajustes.png) |
| **Code review.** Cada achado com o cenário de falha e a sua decisão: aceito (com dica para a correção), corrigido à mão, não procede | **Ajustes do projeto.** Comando de teste, nota mínima e o QA com o projeto rodando (e um navegador isolado) |
| ![Acesso pelo celular](docs/prints/desktop-celular.png) | ![Tema Preto e branco](docs/prints/desktop-preto-e-branco.png) |
| **Celular.** Ligar o acesso mostra o QR code (os valores do print são de exemplo) | **Preto e branco, escuro.** Um dos quatro temas, cada um no claro e no escuro |

### Celular (Android)

<p>
  <img src="docs/prints/celular-projeto.png" width="200" alt="Projeto: tasks e Entrada do GitHub">
  <img src="docs/prints/celular-task.png" width="200" alt="Task: etapas, pendências e gate">
  <img src="docs/prints/celular-evidencias.png" width="200" alt="Evidências com os ajustes">
  <img src="docs/prints/celular-revisao.png" width="200" alt="Achados da revisão">
</p>

Da esquerda para a direita: o projeto (tasks e a Entrada do GitHub), a task (etapas, pendências e gate), as evidências do QA com os ajustes e os achados da revisão. É a mesma tela do PC, nos mesmos componentes e no tema escolhido lá.

---

## O fluxo de uma task

```text
Especificar ──▶ Planejar ──▶ Implementar ──▶ Revisar ──▶ QA ──▶ Concluída
   gate           gate          gate           gate       gate     (memória, se você pedir)
```

| Etapa | Quem trabalha | O gate (checagens locais, sem IA) |
|---|---|---|
| **Especificar** | Entrevistador + você + Especificador | Objetivo escrito · ≥ 1 critério `CA-xx` · todo critério com texto · ids únicos · nenhuma pergunta em aberto · *(aviso)* termos vagos ("rápido", "fácil"…) e "então…" ausente · *(aviso)* fora do escopo vazio |
| **Planejar** | Planejador + você | Plano escrito · todo critério citado no plano (como será testado) · **você aprovou** (o aprovo cai sozinho se o plano mudar) |
| **Implementar** | Desenvolvedor (ou você) | Os testes e as [checagens](#checagens-sem-ia-antes-do-revisor) do projeto passaram, rodados pelo app, **no código de agora** · nenhuma migração apaga dados · o contrato da API continua compatível |
| **Revisar** | Revisor | **Os testes do projeto continuam passando** · revisão feita · nenhum achado `bloqueia` em aberto · achados aceitos já corrigidos (rodada nova) · nota mínima · revisão mais nova que a última correção · *(aviso)* o que você mudou depois dela |
| **QA** | QA | **Os testes do projeto continuam passando** · todo critério testado · todos passaram · toda linha com evidência · QA feito no código de agora |
| **Concluída** | Você | — O commit e o PR são seus. Aqui, e só aqui, a memória do projeto pode crescer |

**A branch já tem código?** Quando a pasta do projeto tem mudanças em relação à branch principal (com ou sem commit), a faixa abaixo das etapas mostra **Atualizar pelo código**, do Especificar ao Implementar. Uma execução só: o **Conferente** lê o diff, a spec, as respostas e os anexos e propõe a spec, o plano com um teste por critério e a situação de cada critério (*no código*, *em parte*, *falta*), dizendo onde. Nada muda até você clicar em **Aplicar e aprovar o plano**. Aí a task avança enquanto os gates passam, no máximo até Implementar.
- **Ler não é provar**: os testes do projeto, a revisão e o QA continuam os mesmos. Um critério que o código não cumpre fica na spec, como o que falta.
- **O que falta** vai para o Desenvolvedor em **Implementar o que falta** (e no Seguir sozinho), com a ordem de partir do que já existe.
- **Mexeu no código por fora depois?** Em Implementar, **Reler o código da branch** faz a leitura de novo.
- O app compara a branch que está aberta na pasta: se a task foi feita em outra, troque de branch antes.

**Task pequena.** Para um ajuste de poucas linhas (um texto, uma cor, uma validação), escolha **Pequena** ao criar a task, ou marque **Task pequena** em Especificar (vale também para as que vêm da Entrada). A spec fica só com o objetivo e um critério de aceite, sem Entrevistador, e a task vai de Especificar direto para Implementar. O Desenvolvedor recebe a ordem de fazer a menor mudança possível. A revisão e o QA continuam iguais. Com mais de três critérios, o gate avisa que talvez ela precise de um plano; basta desmarcar.

**Tipo da task.** Bug, tela, endpoint ou refatoração, ao criar a task ou em Especificar. A spec nova já vem com as seções daquele tipo ("Como reproduzir", "Estados da tela", "Contrato", "O que não pode mudar"), e o Especificador cobra as provas que ele pede. Trocar o tipo depois não mexe no que você escreveu.

**Critério em campos.** No cartão dos critérios, **+ Critério em campos** pede dado, quando e então, e **como provar**: comando, HTTP, tela (o navegador do QA) ou Playwright. A escolha vai na spec, depois do id (`- CA-01 [http]: …`), e o QA segue essa prova. Sem escolha, ele decide.

**Dividir uma task grande.** Em Especificar, **Dividir a task…** reparte os critérios em partes. A primeira continua nesta task; as outras viram tasks novas, com a mesma spec e só os critérios delas. Uma parte só vai para o código quando a anterior termina (o gate diz de qual ela depende).

**Seguir sozinho (o piloto automático).** No pé da task, faz os próximos passos enquanto os gates passam: planeja, implementa, roda os testes, revisa, chama o QA. Só roda quando você clica, faz cada ação no máximo uma vez e para no que é seu: uma pergunta, uma proposta de spec, o plano para aprovar, um achado, um critério reprovado, o teto de gasto. Nunca conclui a task.

**Continuar de onde parou.** Se uma execução para no meio (você parou, o app fechou, a rede caiu de vez), a faixa **parou no meio** mostra o que ela já tinha mudado. **Continuar** chama o agente de novo com até onde a outra foi; **Começar do zero** esquece isso, sem mexer no código.

Em qualquer etapa, uma [pergunta de agente](#perguntas-sobre-o-escopo) sem resposta também trava o gate.

Pular um gate é possível, com **justificativa escrita**, que fica no histórico da task.

**O código mudou, o gate percebe.** Depois de cada trabalho do Desenvolvedor, o app roda os testes do projeto sozinho, sem IA (menos quando ele parou para perguntar algo), e o gate cobra que eles passem do Implementar ao QA. O app também guarda um resumo dos arquivos que a verificação, a revisão e o QA viram: se algo mudar depois, por você ou por outro programa, o gate diz quais arquivos e pede para rodar de novo. Se você desfizer a mudança ou só commitar, o resultado continua valendo.
- **Um merge da principal** também conta para os testes e o QA: o código que eles viram mudou. A revisão continua valendo, porque o Revisor só lê o que é da task.
- **Depois da revisão**, o que você muda à mão é só um aviso: quem decide se precisa de outra revisão é você. O que o Desenvolvedor muda pede uma rodada nova.
- **O que muda enquanto os testes rodam** também é só um aviso, porque pode ser um arquivo que eles geram. Se ele mudar de novo na vez seguinte, o app entende que é dos testes e para de avisar.
- **Um arquivo gerado que vive mudando** fora dos testes deve ir para o `.gitignore`.
- **Sem Git**, o app não tem como comparar: vale a data do último trabalho do Desenvolvedor.

**Navegar sem perder o lugar.** A barra de título tem **‹ ›** (voltar e avançar, como num navegador; também `Alt+←`/`Alt+→` e os botões laterais do mouse), e clicar em **Crivo**, no canto, leva ao Início. E as etapas da barra são clicáveis:
- uma etapa **passada** abre só para ler (o gate e o painel dela, com os campos travados) e oferece **Trazer a task de volta para…**, que pula direto para ela (fica uma linha no histórico);
- a etapa **seguinte** avança (com o gate, como o botão do rodapé).

**Excluir uma task.** Na Visão geral, passe o mouse na task: a lixeira ao lado dela apaga, depois de confirmar e sem volta, a pasta da task (spec, histórico, evidências, scripts, dados) e as variáveis de ambiente só dela. O código, as decisões e os aprendizados já gravados ficam. Se ela nasceu de um item do Jira ou do GitHub, ele volta a ficar livre na Entrada. Com uma execução em andamento, é preciso esperar.

**Tags.** No topo da task, **+ tag** cria as suas categorias (`frontend`, `dívida técnica`…): Enter ou vírgula põe, e o campo sugere as que você já usa. Na Visão geral, um clique em uma deixa na lista só as tasks dela; num workspace, a mesma tag vale para todos os projetos. O Ctrl+K também acha uma task pela tag. São só para você se organizar: não vão para os agentes.

**Correção é um botão.** Verificação falhou → *Corrigir com o Desenvolvedor* (ele recebe só a saída do erro). Achados aceitos na revisão → *Corrigir aceitos*. Critérios reprovados no QA → *Corrigir critérios*. Se uma correção quebrar os testes do projeto, o cartão **Verificação** aparece ali mesmo, em Revisar ou no QA, com o erro e o botão para corrigir. Depois, roda-se de novo a etapa (nova rodada, com o histórico das anteriores); no QA, [os scripts](#os-scripts-do-qa) bastam.

**Voltar atrás.** Em Implementar, Revisar e QA, a linha **Última execução** diz quantos arquivos o Desenvolvedor mudou da última vez, e **Desfazer…** devolve todos ao que eram antes, inclusive o que você tinha sem commit. O relato volta junto, e o gate pede para conferir de novo. **Refazer** traz a execução de volta.
- **Se você editou um desses arquivos depois, nada é mudado**, e o app diz quais são. O mesmo vale se o projeto está em outra branch. O que você mudou em outros arquivos fica.
- **Seu Git não é tocado**: nem índice, nem branches, nem histórico. O antes e o depois ficam em `.memoria/tasks/<id>/voltar/`, da última execução e de antes da primeira (para o [Reiniciar](#reiniciar-uma-etapa-ou-a-task)), e são apagados quando a task chega à Concluída.
- **Não volta** o que o Git ignora (`node_modules`, `.env`…), o que está em submódulos e projetos sem Git. Com mais de 300 MB de arquivos novos ou mudados fora de commit, o app avisa no progresso que aquela execução não vai poder ser desfeita.

## Perguntas sobre o escopo

Os agentes perguntam em vez de supor. Uma pergunta existe quando a resposta muda o que vai ser entregue e não está na spec, nas decisões nem no código.

- **Antes da spec**, o **Entrevistador** lê o rascunho (poucas linhas já bastam) e o código e faz de 3 a 7 perguntas: resultado, quem usa, limites, casos de borda e erros, dados que já existem, integrações, exigências. Ele também diz o que entendeu da task, para você conferir. Se o escopo já está fechado, não pergunta nada.
- **Nas outras etapas**, o Especificador, o Planejador, o Desenvolvedor, o Revisor e o QA mandam as dúvidas junto com o trabalho (até 5 por vez): uma escolha que só apareceu no código, um comportamento que a spec não decide, um critério que dá para ler de dois jeitos.

O cartão **Perguntas sobre o escopo** fica logo abaixo das etapas, no PC e no celular. Cada pergunta diz por que importa e traz respostas prontas, a recomendada primeiro. Você escolhe uma, escreve a sua ou clica em **O agente decide** (ele fica com o mais simples e diz o que escolheu). Depois:
- **Responder e…** (escrever a spec, refazer o plano, ajustar o código, conforme a etapa) salva e roda o agente da etapa já com as respostas;
- **Só salvar** guarda o que você respondeu até ali.

Cada resposta vai para `## Perguntas em aberto` da spec (`- [x] pergunta → resposta`) e para o prompt de todos os agentes, acima da spec e do plano. **Mudar** troca uma resposta já dada. Para um agente perguntar mais ou menos, use os artigos dele (**Equipe** › **Abrir**) ou personalize a skill.

## Intervir, pendências e rejeições

A faixa **Pendências e intervenções** fica no topo de toda task.

**Intervir** é para quando o rumo muda no meio de uma etapa (o PO mudou uma regra, você descobriu algo). Você escreve a mudança e, se quiser, marca *também na spec*: ela entra na seção "Mudanças durante a task" da `spec.md`. Se um agente estiver rodando, ele para, a intervenção é registrada e a mesma ação roda de novo já com ela. Toda intervenção ativa (N1, N2…) vai nos prompts seguintes, acima da spec e do plano. **Tirar** a tira dos próximos prompts, mas ela fica no histórico.

**Pendência** é o que depende de fora (outro time, um ambiente fora do ar, uma API) ou de uma decisão de negócio, e não deve travar a próxima etapa. Há três jeitos de criar uma:
- **+ pendência**, com texto livre;
- **Adiar…** num achado da revisão ou num critério do QA;
- **Não travar…** numa checagem do gate.

A checagem presa a uma pendência vira **aviso** (com o selo P1, P2…), na etapa em que foi criada; a dos testes do projeto, até o QA. As pendências em aberto vão na tabela de evidências, para a descrição do PR, e os agentes são avisados para não tentar resolvê-las nem apontá-las como erro. **Resolver** fecha a pendência, e o que ela segurava volta a valer (e a travar, se ainda não passou).

**Rejeições da revisão**, achado por achado:
- **Aceitar**, com uma dica opcional para a correção, que vai junto para o Desenvolvedor;
- **Já corrigi**, quando você mesmo arrumou;
- **Não procede…**, com o motivo, e o Revisor não volta a apontar o mesmo achado;
- **Adiar…**, que vira pendência.

Há também **Aceitar os N sem decisão**, para aceitar de uma vez os que sobraram.

**A tabela do QA** tem uma linha por critério de aceite, antes mesmo de o QA rodar: o resultado, a evidência e como rodar aquele teste (o comando do script, com **Rodar** e **Copiar**, ou os passos para uma pessoa). As três marcas mostram o que o QA achou e aceitam a sua, por cima dele ou sem ele:
- **✓ passou**: se o QA ainda não provou, diga como você conferiu;
- **! passou com ressalva**: diga qual é. Não trava o gate, vira um aviso e vai na descrição do PR;
- **✕ não passou**: diga o que aconteceu e o que era esperado. O critério volta para a correção.

Uma marca sua pode levar também os passos para repetir o teste, e **Desfazer** devolve o que a linha dizia antes. No que não passou, dê uma **dica para a correção** ou use **Adiar…**, que vira pendência.

Depois, **Corrigir N critérios com o Desenvolvedor** ou **Testar de novo só esses N**. Nessa nova rodada, o QA testa só o que faltava. Os que já tinham passado rodam de novo pelo script (a correção pode ter quebrado algum) ou, sem script, mantêm a prova da rodada anterior.

**O QA do time rejeitou a entrega?** Em **O QA rejeitou…**, na etapa QA ou na Concluída, escreva o que ele encontrou e escolha o critério que falhou. Se a spec não previa o caso, escreva o que deveria acontecer, e isso vira um critério novo. A task volta para o QA com o critério reprovado e segue o caminho de sempre:
- **Registrar e corrigir** já chama o Desenvolvedor. Ele recebe o relato e a ordem de reproduzir o caso, achar a causa e escrever o teste que faltava, antes de mudar o código. **Só registrar** serve para juntar vários rejects e corrigir todos de uma vez.
- **Testar de novo** só aprova o critério com um script que reproduz o caso do relato: o script antigo passava com o defeito, e por isso não vale mais. Para ver o defeito acontecer antes de corrigir, teste de novo primeiro.
- Cada reject (RJ1, RJ2…) fica no histórico, embaixo do critério e na tabela para o PR, e continua sendo testado nas próximas rodadas.

## Reiniciar uma etapa ou a task

No pé da task, **Reiniciar…** recomeça de onde você escolher: a etapa atual, uma que já passou ou a task inteira. Sai o que a etapa escolhida e as seguintes fizeram (plano, relato, revisões, rodadas do QA e scripts); ficam as tags, as notas, o histórico e o custo. Duas opções, quando fazem sentido:

- **Voltar o código ao que era antes do Desenvolvedor**: só nos arquivos que ele mudou nesta task, com a lista à vista. O que você mudou neles depois também sai.
- **Apagar a spec também**, para a task inteira: ela volta ao modelo em branco.

**Desfazer**, no alto da task, traz tudo de volta, o código inclusive, enquanto a task não andar depois do reinício. Seu Git não é tocado. O código está em `reinicio.rs` e `voltar_atras/`.

## Aprender com a IA

Em cada etapa, o cartão **Raciocínio e solução da IA** conta como o agente chegou ao que entregou. Ele começa fechado e, ao abrir, mostra primeiro uma pergunta e um campo para você escrever o que faria. **Ver como a IA resolveu** mostra o resto, para comparar:
- o problema, como o agente o entendeu;
- o caminho, passo a passo, com os arquivos;
- o que ele deixou de lado, e por quê;
- a solução;
- o que estudar, com o ponto do seu código em que o conceito aparece.

Uma etapa que já passou mostra o raciocínio dela, e a Concluída junta todos, do começo ao fim da task. O que você escreve no campo fica só na tela: não é gravado nem vai para os agentes. O raciocínio vem na própria resposta de cada agente, sem outra chamada, e só acrescenta um pouco de texto a ela. Para acompanhar **enquanto a etapa roda**, abra o [widget](#widget-no-pc).

## Checagens sem IA antes do Revisor

O que uma ferramenta comum pega não deve gastar tokens do Revisor. Em **Ajustes do projeto** › **Equipe**:

- **Checagens antes do Revisor**: lint, tipos, formatação. Cada comando roda junto dos testes, na verificação, e o cartão diz qual falhou. O Desenvolvedor corrige com a saída dela.
- **Contrato da API**: o caminho do arquivo OpenAPI (3 ou Swagger 2, em JSON ou YAML). O gate compara o de antes da task com o de agora e trava se algo quebrar quem já usa a API: um caminho, um método ou um campo da resposta que saiu, um campo que virou obrigatório, um tipo que mudou. Acrescentar não trava.
- **Migrações que apagam dados**: não precisa configurar. O gate acusa `DROP TABLE`, `DROP COLUMN`, `TRUNCATE`, `DELETE` ou `UPDATE` sem `WHERE` e os equivalentes dos frameworks, só no que a task acrescentou e só no caminho de ida.

Se a mudança é mesmo essa, **Não travar…** pede o motivo e segue. O código está em `migracoes.rs` e `contrato.rs`.

## A branch e a cópia do código da task

No topo da task, **Criar branch…** oferece dois jeitos:

- **Na pasta do projeto**: cria `task/<id>` (você pode mudar o nome) a partir da branch base ou da atual e troca para ela. O que está sem commit vai junto; se houver conflito, o Git recusa e nada muda.
- **Numa cópia do código, só desta task**: um `git worktree` em `<repositório>.copias/<id>`. Os agentes, os testes, o diff e os gates desta task passam a usar a cópia, e a sua pasta fica livre para outra coisa. O que o Git ignora não vem junto: em Equipe, **Preparar a cópia do código** diz o comando que instala as dependências (ex.: `npm ci`). A `.memoria` continua uma só.

**Tirar a cópia** apaga a pasta e deixa a branch com os commits dela. Se houver algo sem commit, o Git não deixa. Numa task com vários projetos, vale para todos. Continua valendo uma execução por vez: a cópia separa os arquivos, não roda dois agentes juntos. O código está em `copia.rs`.

## Os scripts do QA

O QA escreve **um script de teste por critério de aceite**, e quem roda e decide é o app:

- **O resultado é o código de saída**, e não a opinião da IA: 0 passou, 1 falhou, outro = não deu para testar. A evidência da tabela é o que o script imprimiu.
- **Cada script roda duas vezes**, no mesmo ambiente (fuso UTC, por exemplo). Se os resultados forem diferentes, ele é instável e o critério volta como "não testado".
- **Rodar**, na linha do critério, repete só o script dele. **Rodar os scripts de novo** repete todos e cria uma rodada nova, sem IA e sem custo. É o que fazer depois de uma correção: o mesmo script que falhou tem que passar, e a tabela diz isso ("falhou na rodada 1 e agora passa").
- **O Desenvolvedor recebe o comando do script que reprovou**, para ver a falha antes de corrigir.
- **O QA continua sem editar arquivos.** O script vem na resposta, e o app o grava em `.memoria/tasks/<id>/testes/` (`ca-01.mjs`, `ca-02.py`…), fora do Git. Na última rodada, a tabela mostra o comando de cada um, e **Abrir o script** abre o arquivo.
- **Linguagens**: Node (`mjs`), Python, Bash (menos no Windows), PowerShell, PHP e Ruby, conforme o que o PC tiver. Em outra linguagem, o script chama o teste do projeto (ex.: `cargo test nome_do_teste`) e repassa o resultado. O limite é de 5 minutos por execução.
- **Playwright**: se o projeto tem o `@playwright/test` instalado, um critério de tela vira um teste dele (`ca-01.spec.ts`), que o app roda sem janela, com a configuração do Crivo (não a do projeto). O endereço é o do [projeto rodando](#qa-com-o-projeto-rodando). Falta o navegador? `npx playwright install chromium`. Um erro para abrir o navegador ou ler o arquivo volta como "não testado", e não como reprovado.
- **Levar para o projeto**: na Concluída, os scripts que passaram vão para uma pasta de testes do projeto (padrão `tests/crivo`), com um `rodar.mjs` que roda todos sem o Crivo, no CI inclusive. O app não grava um script com o valor de um segredo nem escreve por cima de um arquivo que não é dele.
- **Sem script**, vale a evidência que o QA mandar: é o caso do que ele só confere no navegador. Se o código mudar depois, esse critério precisa do QA de novo.

O código está em `src-tauri/src/scripts_qa.rs`; as regras que o QA segue, em `src-tauri/skills/qa.md`.

## Scripts sob medida (no fim da task)

Na etapa **Concluída**, o cartão **Scripts da task** recebe pedidos como "um insert da configuração desta tela" ou "um script que corrige os pedidos sem data". O **Roteirista** lê o código, escreve o script e declara os argumentos dele; o app monta o formulário, e **só você roda**.

- **Argumentos**: texto, número, sim ou não, ou escolha em uma lista, com padrão e obrigatórios. O app confere os valores antes de rodar e os passa na linha de comando (`--tela=clientes`; em PowerShell, `-tela:clientes`), sem passar por um shell. Os últimos valores ficam no formulário.
- **Simular** mostra o que o script faria (em banco, o SQL já com os valores, pronto para copiar), sem mudar nada. **Rodar** pede confirmação e avisa se você ainda não simulou com aqueles valores. O respeito à simulação é uma regra da skill, não uma garantia do app: em banco importante, leia o script antes (o nome dele abre o arquivo).
- **O Roteirista não roda nada**: não tem terminal nem recebe os valores das variáveis. No Claude Code, isso é bloqueado na linha de comando; no Copilot, é uma regra do prompt.
- **Conexão e senha** vêm de Ambiente e dados. O script declara de quais variáveis precisa, o cartão mostra as que faltam, e o que ele imprime volta mascarado.
- **O mesmo motor do QA**: as mesmas linguagens, o mesmo ambiente fixo (fuso UTC) e o botão Parar. A diferença: aqui cada clique roda **uma vez**, sem limite de tempo. A skill pede uma transação e que rodar duas vezes dê o mesmo resultado.
- **Pedir mudança** leva ao Roteirista o script como está (com o que você mexeu à mão) e, se a última vez falhou, a saída dela. A sintaxe é conferida ao gravar; um script quebrado não roda.
- Ficam em `.memoria/tasks/<id>/scripts/`, fora do Git. Quer versionar um? Copie para o projeto.

O código está em `src-tauri/src/scripts_da_task.rs` (e a parte comum com o QA, em `scripts.rs`); as regras, em `src-tauri/skills/scripts.md`.

## QA com o projeto rodando

Em **Ajustes do projeto** › **Equipe**, o cartão **QA com o projeto rodando**:
- **Comando para rodar** (ex.: `npm run dev`), **Endereço** (ex.: `http://localhost:5173`) e quanto **esperar** (padrão 90 s). Antes do QA, o app sobe o projeto com esse comando, já com o ambiente de teste, e espera o endereço responder (qualquer resposta HTTP serve). No fim, ou no **Parar**, derruba o comando e tudo o que ele abriu. Se o projeto cair antes de responder, o erro mostra as últimas linhas da saída.
- **Dar um navegador ao QA**: o QA ganha o [Playwright MCP](https://github.com/microsoft/playwright-mcp) (abrir páginas, clicar, preencher, ler, tirar print). Ele roda num **perfil isolado**, que nunca usa os seus logins nem cookies, sem janela por padrão (marque *Mostrar a janela* para acompanhar). Os prints de prova ficam em `.memoria/tasks/<id>/evidencias/`. Na primeira vez, o `npx` baixa o `@playwright/mcp`.

Qual navegador, conforme a ferramenta do QA:
- **Claude Code** e **GitHub Copilot CLI**: o do Crivo, como descrito acima. No Copilot, a política da sua organização pode bloquear servidores MCP; nesse caso o QA segue sem navegador.
- **Copilot no VS Code**: o chat não recebe MCP de fora. O QA usa o navegador que o chat tiver, se tiver, e o perfil isolado e a janela não dependem do Crivo. Para dar um a ele, uma vez só, abra no VS Code a paleta de comandos › **MCP: Open User Configuration** e inclua:

  ```json
  { "servers": { "playwright": { "command": "npx", "args": ["-y", "@playwright/mcp@latest", "--isolated"] } } }
  ```

Testado de ponta a ponta com o Claude Code (haiku, US$ 0,0044): o app subiu um servidor de exemplo, o QA abriu a página no navegador, provou o critério, e o servidor caiu no fim. Com o Copilot CLI de verdade (1.0.129), o mesmo caminho passou com um modelo de mentira no lugar do da assinatura. O código está em `src-tauri/src/rodando.rs`.

## A equipe (agentes de IA)

| Agente | Faz | Ferramentas | Edita código? | Modelo padrão |
|---|---|---|---|---|
| Entrevistador | Pergunta o que falta decidir no escopo, antes da spec | Read, Glob, Grep | não | sonnet |
| Especificador | Reescreve o rascunho em spec SDD | Read, Glob, Grep | não | sonnet |
| Planejador | Abordagem, arquivos, um teste por critério | Read, Glob, Grep | não | sonnet |
| Conferente | Quando a branch já tem código: lê o diff e propõe a spec, o plano e o que falta | Read, Glob, Grep | não | sonnet |
| Desenvolvedor | Implementa e corrige | Read, Glob, Grep, Edit, Write, Bash | **sim** | sonnet |
| Revisor | Code review do diff | Read, Glob, Grep | não | opus |
| QA | Escreve um script de teste por critério; o app roda | Read, Glob, Grep, Bash | não | sonnet |
| Arquivista | Propõe decisões e aprendizados (fim da task) | Read, Glob, Grep | não | haiku |
| Roteirista | Escreve os scripts que você pedir (fim da task); só você roda | Read, Glob, Grep | não | sonnet |
| Engenheiro de harness | Fora das tasks: prepara o projeto para a IA | Read, Glob, Grep, Bash | não (só propõe) | sonnet |
| Analista de negócio | Fora das tasks: fluxos e regras de negócio em HTML | Read, Glob, Grep | não | sonnet |

**Gasto e quedas** (em **Ajustes do projeto** › **Equipe**):

- **Teto de gasto por task**: vem desligado (0). Ligado, os agentes param quando a task chega nele, e você decide se libera mais só para ela. Ele é conferido entre uma execução e outra: a que já começou vai até o fim. O Copilot não informa o custo, então com ele o teto não conta. O custo e os tokens de cada execução continuam visíveis.
- **Tentar de novo**: numa queda de rede, sobrecarga do serviço ou limite de uso, o app espera e tenta outra vez (padrão: 2 vezes; 0 desliga). Se o filtro de conteúdo do serviço de IA barra a resposta, ele também tenta de novo, só com o trabalho: sem a explicação para estudo e sem contar o andamento, então aquela etapa pode ficar sem o cartão do raciocínio. Se o limite só volta depois de uma hora, ele para e diz. Um erro de verdade não é repetido.
- **Outro modelo em cada trabalho**: no cartão do Desenvolvedor e no do QA, um modelo e um esforço por ação. Corrigir um teste ou testar de novo costuma caber num modelo menor.

- Ninguém pode `git commit/push/checkout/reset/stash/...` (bloqueado na linha de comando, não só no prompt). O próprio app só **lê** o Git, com duas exceções que são um clique seu: [Atualizar com a branch principal](#atualizar-com-a-branch-principal) e [a branch e a cópia do código da task](#a-branch-e-a-cópia-do-código-da-task).
- Todos cumprem a [Constituição](#a-constituição) do projeto, e cada um pode ter a [sua própria](#a-constituição-de-cada-agente).
- **Ferramenta**, modelo e esforço se ajustam por agente, por projeto (**Ajustes do projeto** › **Equipe**). O cartão **A equipe toda** troca a ferramenta (e, se quiser, o modelo e o esforço) de todos de uma vez. Veja [Ferramentas e modelos](#ferramentas-e-modelos).
- Cada skill (o prompt do papel) pode ser personalizada por projeto: o botão copia a padrão para `.memoria/skills/<nome>.md` e o app passa a usar a sua.

## Ferramentas e modelos

Cada agente pode trabalhar com uma ferramenta diferente, e o modelo se escolhe numa lista (ou se digita outro):

| Ferramenta | Como roda | Resposta | Mostra o custo | Bloqueios da Constituição | Ambiente |
|---|---|---|---|---|---|
| **Claude Code** (padrão) | `claude -p`, sem janela | validada por JSON Schema | sim | no CLI + gate | sim |
| **GitHub Copilot CLI** | `copilot -p --allow-all`, sem janela | bloco ```json na última mensagem | não | Git e escrita (para quem só lê) por `--deny-tool`; protegidos só pelo gate | sim |
| **Copilot no VS Code** | `code chat -m agent`: você acompanha e aprova lá | o agente grava `.memoria/tasks/<id>/.resposta-<ação>.json` e o app espera; ou você cola a resposta | não | só o gate | não |

Enquanto espera o VS Code, o painel de progresso mostra o que fazer: **Abrir o VS Code**, **Mandar de novo** (o pedido vai de novo ao chat), **Abrir o pedido** ou **Copiar o pedido** (ele fica em `.memoria/tasks/<id>/.pedido-<ação>.md`, apagado no fim) e **Colar a resposta…**, para quando o agente responde no chat em vez de gravar o arquivo. Se o arquivo de resposta tiver JSON inválido, o app avisa uma vez e continua esperando a versão corrigida.

O que é do app vale para as três: o prompt (Constituição, skills, conceitos, ambiente pelo nome), a máscara de segredos no que volta, a leitura da resposta e os gates. Ex.: Revisor no Copilot com um modelo de outra família, para uma revisão independente.

**Não testado de ponta a ponta:** o Copilot CLI só rodou com um modelo de mentira (faltou uma conta com assinatura), e o chat do VS Code não foi acionado de verdade (o fluxo de espera, colar e reenviar foi testado com um `code` de mentira no PATH). Os argumentos usados no CLI são `--model`, `--reasoning-effort`, `--allow-all`, `--deny-tool=shell(git …)` e, no QA com navegador, `--additional-mcp-config`; um prompt grande vai pela entrada padrão, porque a linha de comando do Windows tem limite. A leitura da resposta tem testes.

## Jira e GitHub (a Entrada)

Traga as tasks de um quadro do Jira e as issues de um repositório do GitHub para o projeto, **atualizadas sozinhas**.

1. **Ajustes do projeto** › **Jira e GitHub**. Na sua conta: o endereço do Jira, a autenticação (token pessoal no Jira Server/Data Center, ou e-mail + API token no Jira Cloud) e o intervalo de atualização (padrão 60 s, mínimo 15). O **token fica no Gerenciador de Credenciais do Windows**, nunca num arquivo. O GitHub usa o `gh` já logado (`gh auth login`).
2. No mesmo lugar, as **fontes do projeto** (gravadas no `projeto.json`): o id do quadro e/ou uma JQL, e o `dono/repositorio` com um filtro (`is:open assignee:@me`).
3. A **Entrada** aparece na Visão geral, com os primeiros itens (**Mostrar todos** abre o resto) e um campo de pesquisa que procura em todos: cada item com a chave, o status, o responsável e as etiquetas, e um selo **novo / mudou** quando alguma coisa mudou desde a última busca. **Criar task** cria a task com o título `CHAVE · título` e a descrição (Jira wiki e ADF viram Markdown) no Contexto da spec, com as etiquetas como tags da task. Depois, o botão vira **Abrir task**, e o cabeçalho da task mostra o status atual no Jira/GitHub.
4. **Pesquisar na Entrada**: o campo no topo dela filtra enquanto você digita, por chave, título, status, tipo, responsável, etiqueta ou origem, em qualquer ordem e sem ligar para acentos (`Esc` limpa). A partir de 3 letras, procura também em **todas as tasks do Jira** que a sua conta vê e em todas as issues do repositório, abertas ou fechadas, pelo título ou pela chave (`LOJA-2755`), sem olhar o quadro, a JQL nem o filtro. Basta a conta do Jira conectada: o projeto não precisa ter fontes. O que não estava na Entrada aparece em **Fora da Entrada** (até 50 por fonte, os mexidos por último primeiro), também com **Criar task**. No Jira, os acentos contam nessa busca.

5. **Anexos**: uma task criada pela Entrada traz sozinha os arquivos do item, inclusive os dos comentários: até 20, de até 10 MB cada. Eles ficam em **Anexos do Jira** (ou **do GitHub**), no alto da task, com **Abrir** e **Buscar de novo**; numa task que já existia, clique em **Buscar anexos**. Os agentes recebem a lista e leem os que ajudam (imagem, PDF, texto); Word, Excel, zip e vídeo ficam só para você. Um programa ou script nunca é baixado, e o que não veio aparece com o motivo. No GitHub, anexo é o arquivo arrastado para o texto da issue. No celular, a lista é só para ver.

Por que "de tempos em tempos" e não webhook: webhook exigiria expor este PC na internet. Com 60 s, na prática é ao vivo, e o evento `entrada` só troca o cartão da Entrada (o editor da spec não perde o cursor).

O app só **lê** o Jira e o GitHub: não muda status, não comenta, não fecha issue.

## Harness e regras de negócio

Dois agentes que olham o **projeto inteiro**, fora das tasks (**Ajustes do projeto** › **Harness e regras**). Usam a mesma vaga, o mesmo painel de progresso e o mesmo **Parar** das tasks, e a ferramenta e o modelo de cada um se ajustam em Equipe, como os outros.

**Engenheiro de harness.** Descobre a stack e os comandos, **roda de verdade** build, testes e lint (o *baseline*, com a evidência de cada um) e propõe:
- o `CLAUDE.md` inteiro (curto: como rodar, mapa, convenções, o que nunca fazer; mantém os aprendizados que já existirem);
- as permissões do `.claude/settings.json` (o que pode e o que nunca pode rodar), que se **juntam** às que já existem;
- o comando de teste do projeto;
- arquivos protegidos para a Constituição.

Nada é escrito sozinho: você marca o que aplicar. A proposta fica em `.memoria/harness.json`.

**Analista de negócio.** Segue o código a partir dos pontos de entrada e gera `.memoria/regras-de-negocio.html`, no estilo de um relatório: veredito e números no topo, as camadas da arquitetura, **um fluxograma por fluxo** (início e fim, decisões com o que acontece no "não", riscos ligados à análise), as **regras de negócio de cada etapa** com o `arquivo:linha` e o que as garante (validação, constraint, teste, nada), o que está bom, o que precisa de atenção (por gravidade) e por onde começar.

- Quem escreve o conteúdo é a IA (JSON por schema, `.memoria/regras-de-negocio.json`); quem monta o HTML é o Rust (`relatorio.rs`). O desenho é sempre o mesmo e a IA não gasta tokens escrevendo HTML.
- As regras (até 40 linhas) passam a ir para o **Especificador, o Planejador, o Revisor e o QA**, com o pedido de dizer explicitamente quando a task muda uma delas.

## Task com vários projetos

Quando uma entrega mexe em mais de um projeto (a API e o app, por exemplo): na task, **Projetos › + outro projeto** (dos recentes ou outra pasta), com o papel de cada um. A task continua morando na `.memoria` do projeto principal.

| Para manter o contexto entre eles | Onde |
|---|---|
| Todo agente recebe o bloco "Projetos desta task": pasta, branch, comando de teste e as **decisões** de cada projeto | `multiprojeto::bloco_para_prompt` |
| Acesso às pastas (`--add-dir`); o Claude Code também lê o `CLAUDE.md` de cada uma | `claude.rs`, `copilot/` |
| O Planejador escreve os **contratos entre projetos** (quem produz, quem consome, como testar); o gate avisa se o plano não cita um projeto | skill `planejar.md`, `gates::gate_planejar` |
| O Revisor recebe o diff de cada projeto e confere **os dois lados de cada contrato** | `multiprojeto::diff_combinado`, skill `revisar.md` |
| A verificação roda o comando de teste **de cada projeto**; os gates conferem os protegidos (Constituição de cada um) e segredos em todos | `multiprojeto::verificar_todos`, `multiprojeto::fatos` |
| Abrindo o outro projeto, a tela mostra as **tasks de fora que mexem nele** (de outros projetos e de workspaces) | `multiprojeto::tasks_relacionadas` |

Se os projetos andam sempre juntos, em vez de montar isso em cada task, crie um **workspace**.

## Workspaces

Um workspace reúne vários projetos sob um escopo só, como no VS Code. No **Início › Abrir workspace…** (ou na barra lateral, sem projeto aberto), escolha um que já existe, crie outro (nome, projetos e o papel de cada um) ou **importe um `.code-workspace`** do VS Code: o Crivo lê as pastas, mostra o que veio e você confirma.

O workspace se abre como um projeto e tem tudo o que um projeto tem: tasks, decisões, Constituição, ambiente, equipe e Entrada. O que muda:

| | No workspace | Nas tasks de cada projeto dele |
|---|---|---|
| **Tasks** | Nascem com todos os projetos (desmarque os que ela não toca). O plano, o diff, os testes, a revisão e os gates olham cada um | Continuam só do projeto |
| **Decisões** | Vão para o Planejador e o Revisor | Entram junto com as do projeto, marcadas com o nome do workspace |
| **Constituição e anexos** | Valem em todos os projetos | Valem também: os artigos entram como W1, W2…, e os arquivos protegidos são bloqueados no CLI e no gate, contados a partir da raiz de cada projeto |
| **Aprendizados** | No `CLAUDE.md` do workspace | O Claude Code lê junto com o `CLAUDE.md` do projeto |
| **Teste, branch base, nota mínima e executáveis** | Os de cada projeto; não há o que ajustar no workspace. Vale a nota mínima mais exigente entre os projetos da task | Os do projeto |
| **Ambiente, equipe e QA rodando** | Os do workspace (a equipe começa igual à do primeiro projeto preparado) | Os do projeto |

- **No fim da task, você escolhe onde gravar cada item da memória**: numa task de workspace, nele ou em um dos projetos (só os que já têm `.memoria`); numa task de projeto, nele ou no workspace.
- **Nada muda nas pastas dos projetos.** O workspace mora na pasta de dados do app (`%APPDATA%\dev.crivo\workspaces\<nome>\`), com a sua própria `.memoria/`. Um projeto pode estar em vários, e apagar o workspace apaga só a memória dele.
- **Abrir no VS Code**, no menu **⋯** da Visão geral, abre todos juntos, pelo `<nome>.code-workspace` que o Crivo mantém em dia. As configurações que você puser nesse arquivo ficam; só a lista de pastas é do Crivo.
- **Harness e regras de negócio** são de cada projeto: o workspace não tem código. As regras já mapeadas dos projetos entram nas tasks dele.
- **No celular e em outro PC**, dá para abrir e trabalhar nos workspaces. Criar, mudar e apagar é só no próprio PC, porque isso libera o acesso a pastas novas.

## Atualizar com a branch principal

À direita da **barra de título**, uma pílula discreta resume como estão os repositórios em relação à branch principal do remoto: um ponto de cor e um texto curto, como "4 com problema". Vale a cor do que mais precisa de você:

- **verde**: todos têm tudo o que há na principal;
- **amarelo**: há commits da principal para trazer;
- **vermelho**: algum precisa de você (mudanças sem commit no caminho, merge pela metade, falha ao falar com o remoto…);
- **cinza**: nada a comparar (sem remoto).

Os repositórios são a pasta aberta **e os que estão dentro dela** (até 4 níveis; ficam de fora submódulos, pastas ocultas e as de dependências e build, como `node_modules`). Num workspace, os de cada projeto dele.

O clique nela abre a lista: cada repositório com a sua cor, a branch, quantos commits faltam e o botão **Atualizar**, além do **Atualizar todos**. O app confere ao abrir o projeto e a cada 10 minutos, só com `git fetch`, que não toca nas suas branches nem nos seus arquivos.

Em cada repositório que você manda atualizar, o app:

1. busca o remoto (`git fetch`) e acha a principal: a **branch base** dos ajustes do projeto ou, se ela não existe no remoto, a padrão dele;
2. se a branch atual não tem commits próprios (é o caso de quem está na `main`), só avança (`--ff-only`);
3. se tem, junta a principal nela com um merge.

No fim, a mesma lista diz o que aconteceu em cada um: atualizado (e quantos commits entraram), já estava em dia, não mexi (e por quê), conflito (e em quais arquivos) ou falhou.

- **Conflito** é desfeito na hora (`git merge --abort`): o projeto fica como estava, e o merge é seu, no editor.
- **Mudanças sem commit** nunca são tocadas. Se elas atrapalham, ou se seria preciso um merge com elas no meio, o app não mexe no projeto e avisa.
- **Nunca** faz push, rebase, stash, reset nem troca de branch aqui, e não roda enquanto um agente trabalha.
- O diff que o Revisor recebe continua só com o que é da task, mesmo com a `main` do PC atrasada.
- Se há task em andamento e veio código da principal, o gate dela pede os testes e o QA de novo. A revisão continua valendo.

O código está em `src-tauri/src/sincronizar/`. Só ele e o `copia.rs` (a branch e a cópia da task) escrevem no seu Git.

## A Constituição

As regras que todo agente cumpre, em toda task (**Ajustes do projeto** › **Constituição**):

- **Artigos fixos (F1–F6)**, que vêm com o app: o Git é do dev, a spec é o escopo, segredos ficam no ambiente, arquivos protegidos não se tocam, a `.memoria/` é do app, nada de documentação não pedida.
- **Artigos do projeto (A1, A2…)** e **arquivos protegidos** (padrões estilo `.gitignore`), em `.memoria/constituicao.md`.
- **Anexos**: arquivos que explicam os artigos (o padrão de API do time, um guia de estilo, um contrato em PDF, um diagrama). Aceita texto, PDF e imagem, até 10 MB cada e 20 por projeto; um Word ou Excel, exporte antes para PDF ou CSV, porque os agentes não leem esses formatos. O app guarda uma cópia em `.memoria/anexos/`, e em cada anexo você diz **quando consultar** ("ao criar ou mudar um endpoint"). Um artigo pode citar o anexo pelo nome.

**O conteúdo dos anexos não vai no prompt**, só a lista com o caminho e quando consultar: o agente abre o que tiver a ver com a task. Assim um PDF grande não gasta tokens em toda execução. O que precisa valer sempre deve ser um artigo.

**Erro repetido vira regra.** O Revisor dá a cada achado o nome da classe do erro (`entrada-sem-validacao`) e a regra que o evitaria. Quando a mesma classe aparece em **três tasks**, o app sugere um artigo, na etapa Revisar e no alto da tela Constituição, com os casos. Você ajusta o texto e clica em **Virar artigo da Constituição**, ou em **Não é uma regra**; nos dois casos ela não é sugerida de novo. A contagem é do app e não gasta IA. Não contam os achados que você descartou nem as revisões feitas antes desta versão, que não têm o nome da classe.

Cada regra é garantida em camadas, e não só pedida:

| Camada | O que faz |
|---|---|
| Prompt | A Constituição inteira vai no prompt de sistema de todo agente, antes de qualquer outra instrução |
| Bloqueio no CLI | O Claude Code recusa `Edit`/`Write` nos arquivos protegidos e na `.memoria/`, e `Read` em `.memoria/ambiente/` (conferido com o CLI de verdade) |
| Gate | Do Implementar ao QA, o gate barra se um arquivo protegido mudou por outro caminho (ex.: um comando no terminal) ou se o valor de um segredo apareceu no código |
| Revisão | O Revisor aponta como `bloqueia` o código que fere um artigo (`Constituição A2`) |

## A Constituição de cada agente

Além da Constituição do projeto, cada agente pode ter regras e conhecimentos só dele (**Ajustes do projeto** › **Equipe** › **Abrir** no cartão do agente):

- **Artigos próprios** (DEV1, QA1, REV1…): regras que só ele cumpre. Ex.: "Escreva o teste antes do código e mostre-o falhando" para o Desenvolvedor, "Teste sempre os valores-limite" para o QA. Ficam em `.memoria/projeto.json` › `equipe`, por projeto.
- **Conceitos** da sua **biblioteca pessoal** (ícone de livro, no pé da barra lateral): o que você estuda em livros e cursos, escrito como instrução curta (TDD, testes Arrange-Act-Assert, valores-limite, testes de caracterização, revisão por risco…). A biblioteca vale para todos os projetos e fica na pasta de dados do app (`%APPDATA%\dev.crivo\biblioteca\<id>.md`). Há exemplos para começar, escritos para o app: leia, adicione e reescreva com as suas leituras. Com um projeto aberto, os botões em **Quem aplica**, embaixo do conceito, dão ou tiram o conceito de cada agente; a tela do agente faz o mesmo.
- **Pacote inicial**, na mesma tela: um botão põe os conceitos sugeridos na biblioteca e dá a cada agente do projeto aberto os que servem para o papel dele, no máximo três. Só acrescenta: não muda o que você já escreveu, nem o modelo, nem os conceitos que você escolheu. TDD, AAA e caracterização ficam fora, como exemplos, porque mudam o jeito de trabalhar.

  | Agente | Conceitos |
  |---|---|
  | Entrevistador | requisito por exemplos |
  | Especificador | requisito por exemplos; um termo, um significado |
  | Planejador | projetar duas vezes; mudar contrato sem quebrar quem usa; quando o outro lado falha |
  | Conferente | requisito por exemplos |
  | Desenvolvedor | cada erro, uma reação; teste o resultado, não o caminho; depurar é reduzir a busca |
  | Revisor | revisão orientada a risco; duas execuções ao mesmo tempo; segurança nas fronteiras |
  | QA | partição de equivalência e valores-limite |
  | Arquivista | decisão que ainda faz sentido em um ano |
  | Roteirista | corrigir dado com volta |
  | Engenheiro de harness | instrução para IA: só a que evita um erro |
  | Analista de negócio | um termo, um significado |

O prompt de sistema de cada agente é montado nesta ordem de autoridade (em conflito, vale o que vem antes):

```text
Constituição do projeto (F1–F6, A1…)  →  Constituição do agente (DEV1…)  →  regras comuns  →  skill  →  conceitos
```

A tela do agente mostra a **prévia do prompt** montado e quantos tokens cada parte ocupa: tudo ali vai em toda execução dele (depois da primeira, lido do cache, mas ainda ocupando contexto). Conceito curto rende mais.

## Ambiente e dados de teste

O que o QA e o Desenvolvedor precisam para testar de verdade (**Ajustes do projeto** › **Ambiente e dados**, e o cartão **Ambiente de teste** nas etapas Implementar e QA):

- **Variáveis** (URLs, usuários, senhas de homologação) em `.memoria/ambiente/comum.env` e `<task>.env` (o da task vale por cima). A pasta tem um `.gitignore` com `*`: nada vai para o Git.
- **Os valores nunca vão para o prompt.** Chegam como variáveis de ambiente do processo do Desenvolvedor e do QA (e do comando de teste): os comandos de terminal deles enxergam `$BASE_URL`. O prompt leva só os nomes. Os outros agentes nem recebem os valores.
- **Segredos** (nomes com SENHA, TOKEN, SECRET, KEY, CHAVE, PASS…) ficam escondidos na tela, são **mascarados** (`‹NOME›`) em tudo o que volta (resposta, progresso, saída dos testes) e o gate os **caça no código** da task.
- **Dados de teste** sem segredo (payloads, massas, coleções `.http`) em `.memoria/dados/` (do projeto) e `.memoria/tasks/<id>/dados/` (da task), fora do Git como toda a `.memoria`. Os agentes recebem a lista e leem o que precisarem.

## A memória do projeto

Ao abrir um projeto pela primeira vez, o app mostra o que vai criar e pede um clique:

```text
<seu-projeto>/
  CLAUDE.md                  (opcional, enxuto) regras do projeto: o Claude Code lê em toda execução
  .memoria/                  sempre fora do Git
    .gitignore               "*": a pasta inteira fica fora do Git (o app garante)
    README.md                o que é a pasta
    projeto.json             comando de teste, branch base, nota mínima, modelos
    projeto.ilegivel-*.json  cópia de um projeto.json com erro, feita antes de gravar por cima
    decisoes.md              decisões do projeto, com o porquê
    constituicao.md          artigos do projeto e arquivos protegidos
    erros-repetidos.json     as classes de erro que você já decidiu (viraram artigo ou não são regra)
    anexos/                  anexos da Constituição (anexos.json: quando consultar cada um)
    ambiente/                variáveis de teste (fora do Git: .gitignore com *)
    dados/                   dados de teste sem segredo
    skills/<nome>.md         (opcional) suas versões das skills
    tasks/<NNN-slug>/
      spec.md                a spec da task: sua, editável
      estado.json            etapa, QA, revisões, custo, histórico (do app)
      conferido.json         o resumo dos arquivos que a verificação, a revisão e o QA viram
      anexos/                os arquivos que vieram do Jira ou da issue (anexos.json: quando, e o que não veio)
      testes/                os scripts do QA, um por critério
      scripts/               os scripts que você pediu no fim da task
      voltar/                o código antes da primeira execução, e antes e depois da última (para desfazer e reiniciar)
```

- **A `.memoria/` nunca vai para o Git.** O app grava um `.memoria/.gitignore` com `*` ao preparar o projeto, ao abri-lo e em toda gravação lá dentro, sem mexer no `.gitignore` do projeto. Se a pasta já tinha arquivos commitados (de antes dessa regra), a Visão geral avisa e mostra o comando que os tira do Git sem apagar do disco (`git rm -r --cached .memoria`); o app não roda nada no Git, só lê. O `CLAUDE.md` fica na raiz e é versionado normalmente.
- **Cópia de segurança**: como a `.memoria/` fica fora do Git, ela só existe no seu disco. No fim da **Visão geral**, escolha uma pasta (de preferência sincronizada) e o app guarda nela um `.zip` por dia, ao abrir o projeto, e fica com os 15 mais novos. As variáveis de ambiente **não vão**. **Restaurar…** guarda antes a memória de agora e escreve por cima; o que você criou depois da cópia continua.
- Um **workspace** tem uma `.memoria/` igual, fora dos projetos, com o `workspace.json` (o nome e os projetos). Veja [Workspaces](#workspaces).
- A memória **só cresce no fim da task, a pedido seu**: na etapa Concluída, o Arquivista sugere (ou você escreve) itens; **decisões** vão para `decisoes.md` e **aprendizados** para a seção `## Aprendizados` do `CLAUDE.md`. O backend recusa gravar memória em qualquer outra etapa.
- O Planejador e o Revisor recebem as decisões no prompt: o review aponta quando o código contraria uma decisão registrada.

## O histórico completo

Na etapa **Concluída**, o histórico da task é um cartão que começa fechado: etapas, execuções de IA, uma a uma (custo, tokens, duração), rodadas de revisão e QA, pendências e intervenções, agrupados por dia. Filtros por tipo (com a contagem), ordem dos mais novos ou dos mais antigos e **Tela cheia**.

## Editar a spec (sem ver a sintaxe)

O cartão da spec é **um documento só**: você lê e escreve no mesmo lugar, já formatado, com o gate ao lado. Salva sozinho enquanto você digita.

- **+ Critério** e **+ Pergunta** acrescentam o item na seção certa, no formato que o gate reconhece (o critério já vem com o próximo número: `CA-04:`). **Enter** no fim de um critério cria o seguinte; Enter num item vazio sai da lista.
- A barra tem texto, seção, subtítulo, negrito, itálico, código, listas, caixa de marcar, tabela (com + e − linha/coluna) e bloco de código. Clicar na caixa ☐ marca a pergunta como respondida.
- `Ctrl+B`, `Ctrl+I`, `Ctrl+Z`/`Ctrl+Y`, `Ctrl+S`, `Tab`/`Shift+Tab` (nível da lista ou próxima célula), `Ctrl+Enter` (marca a caixa).
- As orientações do modelo (os comentários `<!-- -->`) aparecem em cinza, só como ajuda.
- Quem gosta de Markdown digita `- `, `## `, `[ ] `, `` `código` `` ou `**negrito**` e vê formatado na hora, ou troca para **Markdown** no topo do cartão e edita o arquivo como texto.

**O arquivo continua sendo o mesmo `.md`**, e o que você não tocou não muda: cada bloco lembra o trecho de onde veio, e só o que foi editado é escrito de novo. A **Constituição** e a spec no celular (**Ver | Editar**) usam o mesmo editor.

Da Implementação em diante, a spec aparece num cartão recolhível "Spec da task", só para ler. As propostas do Especificador e do Planejador também aparecem formatadas. Nada usa `innerHTML`: `src/markdown.ts` monta os elementos com `h()`, então um `.md` (ou um texto colado) não consegue injetar nada na tela.

## App do celular (Android)

Controle o Crivo do PC pelo celular, **no mesmo Wi-Fi**. O PC continua fazendo o trabalho (roda o Claude, lê os projetos); o celular é o controle remoto. Os dois precisam estar na **mesma versão** do Crivo (2.0 com 2.0): com uma diferente, o app avisa qual atualizar. Vale também para [outro PC](#controlar-outro-pc).

1. No PC: ícone de celular, no pé da barra lateral › **Ligar**. Aparecem um **QR code**, o endereço (ex.: `192.168.1.3:7420`) e um código (ex.: `UVVH-MK5A`). Na primeira vez, o Firewall do Windows pergunta: permita em redes privadas. Se a porta 7420 já estiver em uso (por exemplo, outra cópia do Crivo aberta), o app usa a próxima livre, até a 7429, e o endereço e o QR code já vêm com ela.
2. No celular: instale o APK (veja abaixo), abra e toque em **Ler QR code**. Na primeira vez, ele pede a câmera. Também dá para digitar o endereço e o código.
3. **Manter conectado** (marcado por padrão): o celular troca o código por um token próprio e continua entrando mesmo quando o PC gera um código novo (ao religar o acesso ou reabrir o Crivo). O acesso ainda precisa estar ligado no PC. No PC, em Celular, a lista **Celulares que ficam conectados** mostra cada aparelho (com o último uso) e **Desconectar** tira o acesso dele na hora; no celular, **Trocar de PC** também o apaga lá. Sem marcar, vale o jeito antigo: o código muda a cada vez que o acesso é religado, e o celular volta sozinho para a tela de conectar, com o endereço preenchido.
4. Pelo celular dá para fazer o mesmo que no PC:
   - ver projetos e tasks (as concluídas ficam recolhidas);
   - ver a **Entrada** (Jira/GitHub) e criar uma task a partir de um item;
   - ver o resumo do harness e das regras de negócio;
   - ver o gate (com **Não travar…**) e a spec, para ler ou editar;
   - aplicar ou descartar propostas e aprovar o plano;
   - rodar cada agente e acompanhar o progresso (com **Intervir**);
   - rodar a verificação;
   - decidir os achados da revisão (aceitar com dica, já corrigi, não procede, adiar);
   - ajustar os critérios do QA (dica, conferi à mão, adiar), **testar de novo só esses** e registrar o que o QA do time rejeitou;
   - pôr tags nas tasks e filtrar por elas, e ver o raciocínio da IA em cada etapa;
   - criar e resolver pendências;
   - avançar ou voltar de etapa e gravar a memória;
   - **seguir sozinho**, continuar uma execução que parou no meio e liberar mais gasto.

A tela é a mesma do PC: os mesmos componentes (barra de etapas, gate, faixa de pendências, leitor de Markdown) e o mesmo CSS, com o tema que estiver escolhido no PC (o Vidro vira Mínimo Plus, porque o celular não tem o efeito de janela).

Segurança: desligado por padrão; código novo a cada vez que liga (o QR code leva só o endereço e o código, nada mais); o token de "Manter conectado" só é criado com o código do momento, e o PC guarda só o hash dele (`aparelhos.json`, na pasta de dados do app); 10 códigos ou tokens errados seguidos desligam; só projetos já abertos no PC; **as variáveis de ambiente nunca saem pela rede** (a conexão no Wi-Fi é HTTP, sem criptografia: use em redes que você confia). Fechar o app do PC desliga.

**Notificações.** Na lista de projetos, ligue **Avisar neste celular**: ele notifica quando um agente termina, falha ou pergunta, mesmo com o app fechado. Não passa por nenhum servidor: é o celular que pergunta ao PC, no mesmo Wi-Fi. O que você pediu pelo celular é acompanhado de perto (a cada 15 s, com uma notificação fixa enquanto roda); o que começou no PC, a cada 15 minutos, o mínimo que o Android permite.

**Widgets na tela inicial do Android** (toque e segure na tela inicial › Widgets › Crivo): **Progresso** (a task aberta no celular, etapa e gate), **Etapas** (as etapas, com **Avançar** quando o gate passou) e **Histórico** (o histórico geral do projeto). Eles mostram o projeto e a task abertos no app e se atualizam ao abrir o app e a cada 30 minutos.

Gerar o APK (uma vez: Android SDK, NDK e `rustup target add aarch64-linux-android`; o JDK 17+):

```powershell
$env:JAVA_HOME = "C:\Program Files\Java\jdk-21.0.12"; $env:ANDROID_HOME = "$env:LOCALAPPDATA\Android\Sdk"; $env:NDK_HOME = "$env:ANDROID_HOME\ndk\29.0.14206865"
```

```powershell
npm run mobile:android:init
```

```powershell
npm run mobile:android
```

O APK sai em `mobile/src-tauri/gen/android/app/build/outputs/apk/universal/debug/app-universal-debug.apk` (de depuração: instale permitindo "fontes desconhecidas"). Para testar a tela do celular no PC, sem Android: `npm run build:mobile`, sirva `mobile/ui/` num servidor local e abra no navegador (ele conversa com o PC por `fetch`).

## Widget no PC

O ícone de **Widget**, no pé da barra lateral, mostra ou esconde uma janelinha na área de trabalho com o projeto aberto no Crivo:

- a **task atual**: a aberta no Crivo, ou outra que você escolher ali;
- a **etapa** e o gate dela, com **Avançar** (se o gate não passou, ele pede o motivo) e **Abrir no Crivo**;
- o que está **rodando agora**: o **raciocínio do agente, ao vivo** (o pensamento mais novo em cima, com os quatro anteriores), e a última coisa que ele fez.

Os agentes pensam em voz alta: a cada descoberta, hipótese ou escolha, contam em uma ou duas frases o que viram, o que concluem e o que vão fazer. As mesmas frases se destacam no painel de execução do PC e do celular, e a mais nova aparece no widget **Progresso** do Android quando ele se atualiza. Isso vale com o Claude Code; no Copilot CLI, a saída dele aparece como veio.

Arraste pelo topo; o alfinete deixa a janelinha **na frente** das outras. O app lembra onde ela estava e a reabre na próxima vez. Fechar o Crivo fecha o widget.

## Avisos do Windows

Quando um agente termina, falha ou faz uma pergunta e o Crivo **não está na frente**, o Windows avisa, com o nome da task. Clicar no aviso traz o Crivo de volta. Com a janela na frente, nada aparece além do aviso da própria tela. Para desligar, use **Configurações › Sistema › Notificações**, do Windows.

**No Slack ou no Teams.** Em **Ajustes do projeto** › **Jira e GitHub**, o cartão **Avisos no Slack ou no Teams** recebe o endereço de um webhook e escolhe o que avisar: pergunta, falha, fim. Vão só o nome do projeto, o título da task e uma frase; nunca código, spec ou o texto do erro. O endereço fica no Gerenciador de Credenciais do Windows, e o app só aceita os do Slack e do Teams. **Testar** manda uma mensagem na hora.

## Controlar outro PC

Um Crivo pode ser o controle remoto de outro, na mesma rede, do mesmo jeito que o celular: no PC que vai trabalhar, **Celular › Ligar**; no outro, na tela inicial, **Controlar outro PC** (endereço e código, ou cole o link do QR code). A partir daí, a janela inteira mostra os projetos e as tasks de lá (a barra de título mostra **Outro PC · endereço**). O Claude, o Git e os arquivos ficam no PC de lá; as execuções são acompanhadas daqui. O que só faz sentido no próprio PC (variáveis de ambiente, token do Jira, abrir arquivos e pastas) é recusado. **Desconectar** fica na tela inicial.

## Guia do Crivo (onboard)

Na primeira vez que o app abre, um guia em passos apresenta o Crivo e tudo o que ele faz: o fluxo da task, as intervenções, a equipe, os ajustes do projeto, os workspaces, a memória, o celular e o widget, e a aparência. O primeiro passo já deixa trocar o idioma. **Pular o guia** (ou `Esc`) fecha; depois, ele fica no **ícone de interrogação**, no pé da barra lateral.

**Toda funcionalidade nova entra no guia, na mesma entrega**: um item em `PASSOS` (`src/componentes/onboard.ts`). A regra também está no [`CLAUDE.md`](CLAUDE.md), para os agentes de IA.

## Janela e aparência

A janela não tem a moldura do Windows: a **barra de título é da própria tela** (marca, ‹ ›, o campo do Ctrl+K com o lugar onde você está, a situação das branches principais e os botões de minimizar, maximizar/restaurar e fechar, no jeito do Windows 11). Arrastar a barra move a janela e o duplo clique maximiza (atributo `data-tauri-drag-region`); as bordas continuam redimensionando. Fechar a janela para o Claude ou o teste que estiver rodando.

A **barra lateral** mostra só o essencial:
- o projeto, com a branch (clique para trocar de projeto);
- **Visão geral**;
- **Ajustes do projeto**, com as abas Equipe, Constituição, Ambiente e dados, Jira e GitHub, e Harness e regras;
- as **tasks em andamento**, com a etapa de cada uma (as concluídas ficam recolhidas em "Concluídas (n)");
- no pé, que fica à vista mesmo com muitas tasks: o aviso de versão nova, Biblioteca de conceitos, Celular, Widget, Aparência, o Guia do Crivo e o número da versão. Sem projeto aberto, cada um aparece com o nome; com projeto, só o ícone.

**Ctrl+K** (ou o campo no centro da barra de título, que mostra onde você está) leva a qualquer lugar: escreva um pedaço do nome de uma task, de um projeto, de um workspace ou de uma ação, escolha com as setas e abra com Enter. Acentos, maiúsculas e a ordem das palavras não importam. Os projetos dos seus workspaces também estão lá, mesmo os que você nunca abriu, e dá para achar um pelo nome, pelo workspace ou pelo papel dele ("site", "API"). Vazio, mostra as tasks em andamento de todos os projetos e, dentro de um workspace, os projetos dele primeiro.

A barra lateral também se **minimiza** (o botão ao lado de Crivo, no topo, ou `Ctrl+B`): vira uma coluna de ícones, com o nome de cada um na dica e o número de cada task. A escolha fica guardada.

**Diff do código (em teste).** O ícone de + e −, no alto à direita (ou **Ver o diff**, nas etapas Implementar e Revisar), abre um painel com o que mudou desde que a branch saiu da principal, commitado ou não. Numa task, mostra os projetos dela; fora de uma, o projeto ou o workspace aberto. Quem desenha é o [Monaco](https://microsoft.github.io/monaco-editor/), o editor do VS Code, que vem junto com o app (~6 MB) e só carrega quando o painel abre. É só leitura e não aparece ao controlar outro PC. É uma prova de conceito: tudo dela está em um commit, para poder ser revertida.

Quatro temas, cada um no claro, no escuro ou seguindo o sistema (ícone de meia-lua, no pé da barra lateral):

| Tema | Como é |
|---|---|
| **Preto e branco** | Nenhuma cor: só preto, branco e cinzas. Os estados se diferenciam pela forma (erro invertido, aviso só com contorno) |
| **Mínimo Plus** (padrão) | O Preto e branco com três cores, só nos estados: verde (certo), amarelo (atenção, ou nem certo nem errado) e vermelho (errado). Botões, links e destaques continuam sem cor |
| **Vidro** | Janela translúcida do Windows 11, com **Mica** (o papel de parede desfocado) ou **Acrílico** (mostra o que está atrás). Segoe UI, o azul do Windows e cartões translúcidos, no estilo Fluent. Requer Windows 11 |
| **Aurora** | Violeta no claro, turquesa no escuro |

Como funciona: o Rust guarda a escolha em `aparencia.json` (pasta de dados do app), cria a janela já transparente e injeta a escolha na página antes de ela carregar, então a tela nasce no tema certo, sem piscar. As cores são só CSS (`ui/styles/temas.css`); o efeito da janela e a cor da barra de título são do Rust (`src-tauri/src/aparencia.rs`).

### Idioma

Português, **English**, **Español** e **Deutsch**, no mesmo diálogo de Aparência. O idioma vale para a tela, o widget e o celular, e também para as **respostas dos agentes** (uma linha no prompt pede que respondam nele). Datas, números e custos seguem o formato do idioma.

Como funciona:
- O texto do código continua em português. Na tela, cada frase passa por `t("…")` (`src/i18n.ts`), que procura a tradução em `ui/i18n/<idioma>.json`. A chave é a própria frase em português, e `{nome}` marca o que muda.
- As mensagens que vêm do Rust (gates, erros, histórico) passam por `traduzir()`, que também entende os modelos com `{0}`.
- `npm run i18n` lista as frases do código que faltam em cada dicionário (e as que sobram).

Para uma frase nova: escreva em português dentro de `t("…")`, rode `npm run i18n` e acrescente a tradução nos três arquivos.

## Por que gasta menos tokens

1. **Execuções curtas e independentes.** Não há conversa acumulando contexto: cada chamada leva só a spec e o que a ação precisa.
2. **O app monta o contexto.** O Revisor recebe o diff pronto (com limite de tamanho); a correção recebe só os itens a corrigir.
3. **Ferramentas por papel** (`--tools`), **sem MCP** (`--strict-mcp-config`), **sem lista de skills** (`--disable-slash-commands`), **sem sessão salva**.
4. **Resposta por JSON Schema** (`--json-schema`): nada de relatório em prosa.
5. **Gates em Rust**: validar não custa nada.
6. **Custo visível** por task e por execução, com um teto opcional por task.
7. **A spec vai limpa**: as dicas do modelo (`<!-- … -->`) e as seções vazias ficam no arquivo, não no prompt.
8. **Lint, tipos, migração e contrato** são conferidos sem IA, antes do Revisor.
9. **Uma execução que parou continua** de onde estava, em vez de recomeçar.

Medido no teste de ponta a ponta: o Especificador (haiku) reescreveu uma spec por **US$ 0,0034** e ~20 mil tokens, quase todos de cache.

## Por que gasta pouca CPU e memória

O Crivo fica aberto o dia todo: parado, não pode custar nada.

- **O Git, uma vez por operação.** Abrir uma task faz a mesma pergunta ao Git para o gate, o diff e a tela; `git::sem_repetir` roda um processo só por pergunta. A memória vale só naquela operação, então nada aparece velho.
- **O widget só lê quando precisa.** Mudou algo no Crivo, ele se atualiza na hora; por fora (você editando o código), a cada 30 s; escondido, não lê nada. Se os do celular perguntam junto, a leitura é uma só (`painel::resumo_dividido`).
- **O app abre sem carregar tudo.** O Início aparece primeiro, e só então vem o código das outras telas (`telas/sob-demanda.ts`).
- **Ninguém acorda à toa.** A thread da Entrada dorme até a hora da próxima busca.
- **Animação só quando diz algo.** Uma animação sem fim redesenha a janela o tempo todo, e com `backdrop-filter` por perto isso pesa: o desfoque fica só onde o fundo é translúcido (tema Vidro) e não há nada girando.
- **Minimizado, devolve memória.** O app pede ao WebView2 o nível baixo de memória (`descanso.rs`) e volta ao normal ao restaurar. As execuções continuam.

Medido no Chromium, sem placa de vídeo, em % de um núcleo: com um agente rodando, de 57% para 6%; com a Entrada na tela, de 5,5% para 0%. Processos do Git: ao abrir uma task, de 23 para 10; a cada atualização do widget com 6 tasks, de 90 para 8. Da 1.7 para a 2.0: o Início carrega 228 KB de código em vez de 520 e aparece em 119 ms em vez de 132; o PC responde ao celular em 7 ms em vez de 25 (na mediana, sem contar o Wi-Fi); o APK tem 15 MB em vez de 129.

## Rodar

Requisitos: Windows 10/11 (testado), [Rust](https://rustup.rs) 1.82+, Node.js 22+, WebView2 (já vem no Windows 11) e o **Claude Code** 2.1.38 ou mais novo, instalado e logado (`claude` no PATH, ou o caminho em *Ajustes do projeto › Equipe*).

```powershell
npm install          # TypeScript e o CLI do Tauri (só ferramentas de desenvolvimento)
npm run dev          # compila o TS (em modo watch), o Rust, e abre o app
```

```powershell
npm run build        # gera o instalador em src-tauri/target/release/bundle/
```

Testes:

```powershell
npm run check                                                     # os tipos e todos os testes: os da tela e os do Rust
npm test                                                          # só os da tela (testes/*.test.mjs)
npm run i18n                                                      # frases sem tradução em ui/i18n/
cargo test --manifest-path src-tauri/Cargo.toml                   # só o Rust
cargo test --manifest-path src-tauri/Cargo.toml -- --ignored --nocapture   # 7 testes de ponta a ponta com o Claude real (centavos, haiku): Especificador, scripts do QA, script sob medida, máscara de segredo no QA, harness, regras de negócio e QA com navegador; 1 do QA com navegador no Copilot CLI (precisa dele logado); e 1 que baixa a última release. O do Playwright pede CRIVO_TESTE_PLAYWRIGHT=<pasta com o @playwright/test>
```

## Estrutura do repositório

```text
src/            TypeScript da tela (compilado para ui/js/ pelo tsc)
  main.ts         entrada: liga eventos e desenha a tela conforme o estado
  comandos.ts     os comandos do Rust que o PC e o celular usam, com os tipos
  api.ts          os comandos só do PC e quem os leva ao Rust (invoke)
  acoes/          o que cada clique faz; da-task.ts vale para o PC e o celular
  estado.ts       estado da tela + ouvintes
  tipos/          espelho dos tipos do Rust; nomes.ts diz como a tela escreve cada um
  dom.ts          h() para montar HTML e formatadores (datas e números no formato do idioma)
  i18n.ts         t() e traduzir(): a tela em inglês, espanhol e alemão
  navegacao.ts    o histórico de navegação (‹ › da barra de título)
  widget.ts       a página do widget do PC (ui/widget.html)
  tema-inicial.ts aplica o tema e carrega o idioma antes da primeira pintura (script comum, não módulo)
  telas/          início, projeto, equipe, task, barra lateral
  etapas/         um painel por etapa da task
  componentes/    peças reutilizáveis (gate, verificação, editor, diálogo, campos…) e o guia (onboard.ts)
  markdown.ts     o leitor de Markdown (spec formatada), usado também pelo celular
  markdown-escrever.ts  o caminho de volta: do documento editado na tela para o .md
testes/         os testes da tela, que rodam sem abrir o app (node --test + happy-dom)
ui/             o que a janela carrega: index.html, widget.html, styles/ (tokens, temas…),
                i18n/ (en, es, de: os dicionários), js/ (gerado) e vendor/ (o Monaco, copiado do node_modules)
mobile/         o app Android (Tauri mobile): controle remoto do PC pelo Wi-Fi
  src/            TypeScript das telas do celular (reusa os comandos, as ações e os componentes do PC)
  ui/             index.html e mobile.css (base/ é cópia gerada do CSS do PC)
  src-tauri/      Rust do celular: guarda a conexão e faz o HTTP até o PC (cliente.rs)
  plugins/widgets/  os widgets da tela inicial e as notificações do Android (Kotlin) e a ponte com o Rust
src-tauri/      backend em Rust
  src/            comandos/ (a tabela do que as telas podem pedir), fluxo/ (casos de uso), gates/ (as
                  checagens), modelo/ (os tipos), prompts/ (o que vai para a IA) e um arquivo por
                  assunto: o mapa completo está em docs/analise.html
  icons/          icone.svg (a fonte de todos os ícones: `npx tauri icon`)
  skills/         o prompt de cada agente (+ regras comuns)
  schemas/        o JSON Schema da resposta de cada agente
  modelos/        modelos de spec.md, CLAUDE.md e da .memoria; conceitos/ (exemplos da biblioteca)
CLAUDE.md       instruções para agentes de IA (a regra do guia, como testar, convenções)
scripts/        estilos-mobile.mjs (copia CSS e dicionários para o celular), i18n.mjs, monaco.mjs (copia o Monaco para o painel do diff) e release.mjs
.github/        o workflow que publica as releases
docs/notas/     as novidades de cada versão, usadas na release
docs/analise.html  o mapa do projeto
```

## Como estender (receitas curtas)

- **Toda funcionalidade nova (obrigatório):** além da receita dela, um item em `PASSOS` (`src/componentes/onboard.ts`), para aparecer no guia do Crivo, com as traduções.
- **Nova checagem de gate:** uma linha em `gate_<etapa>()`, em `src-tauri/src/gates/`, + um teste em `gates/testes.rs`. A tela mostra sozinha.
- **Mudar o comportamento de um agente:** edite `src-tauri/skills/<nome>.md` (para todos) ou personalize pelo app (só no projeto).
- **Mudar o que um agente devolve:** `src-tauri/schemas/<nome>.json` + o struct `Saida*` em `saidas.rs` + o tipo em `src/tipos/`. Quem trabalha numa etapa também devolve `perguntas` e `explicacao` (um teste em `equipe.rs` confere).
- **Novo comando do backend:** função em `fluxo/` → uma linha na tabela do assunto, em `src-tauri/src/comandos/` → uma linha em `src/comandos.ts` (PC e celular) ou `src/api.ts` (só PC). Um teste confere que os dois lados têm os mesmos nomes e argumentos. O que a rede não pode pedir leva `.so_no_pc("motivo")`.
- **Nova linguagem de script:** um item em `TIPOS` (`src-tauri/src/scripts.rs`) e no `enum` de `schemas/qa.json` e `schemas/scripts.json` (um teste confere).
- **Novo tipo de task:** uma variante em `TipoDaTask` (`modelo/task.rs`), as seções em `src-tauri/modelos/spec-<tipo>.md` e o nome em `NOME_TIPO` (`src/nomes.ts`).
- **Mais uma migração destrutiva:** um item em `CHAMADAS` (`src-tauri/src/migracoes.rs`) + um teste.
- **Novo artigo fixo da Constituição:** um item em `ARTIGOS_FIXOS` (`src-tauri/src/constituicao.rs`). Se o app puder garantir, a garantia vai em `regras_de_bloqueio` ou em `gates::gate_constituicao`.
- **Novo conceito ou artigo de agente:** pela tela (Biblioteca de conceitos; Equipe › Abrir). Para um exemplo novo que venha com o app: um `.md` em `src-tauri/modelos/conceitos/` e um item em `EXEMPLOS` (`src-tauri/src/biblioteca.rs`). Para um agente recebê-lo no pacote inicial, ponha o id também em `PACOTE`, no mesmo arquivo.
- **Novo tema:** um bloco por modo em `ui/styles/temas.css`, a variante em `Tema` (`aparencia.rs`) e em `TemaApp` (`src/tema-inicial.ts`), e um item em `TEMAS` (`src/componentes/aparencia.ts`).
- **Nova ferramenta de IA:** variante em `Ferramenta` (`modelo/config.rs`), item em `catalogo` e braço em `executar` (`ferramentas.rs`); o módulo dela segue o formato de `copilot/`.
- **Algo que o workspace passa para os projetos dele:** parta de `workspace::do_projeto` (`src-tauri/src/workspace.rs`), que diz de quais workspaces um projeto faz parte. O que olha o código numa task passa por `multiprojeto::com_codigo`, que pula a pasta do workspace.
- **Nova frase na tela:** em português, dentro de `t("…")`; depois `npm run i18n` e a tradução em `ui/i18n/en.json`, `es.json` e `de.json`.
- **Novo idioma:** uma variante em `Idioma` (`src-tauri/src/i18n.rs`, com o dicionário no `include_str!`), em `IdiomaApp` (`src/tema-inicial.ts`) e em `IDIOMAS` (`src/componentes/aparencia.ts`), e o arquivo `ui/i18n/<código>.json`.
- **Mais uma informação no widget do PC:** o dado em `painel.rs` (`ResumoPainel`) e o desenho em `src/widget.ts`.
- **Mais uma ação no Ctrl+K:** uma linha em `acoes()` (`src/componentes/paleta.ts`).
- **Trocar o ícone:** edite `src-tauri/icons/icone.svg` e rode `npx tauri icon src-tauri/icons/icone.svg -o src-tauri/icons`; no celular, `mobile/src-tauri/icons/icones.json` (o Android recorta o ícone: a frente vai menor, sobre fundo preto).
- **Nova fonte de tasks (ex.: GitLab, Azure Boards):** as funções `buscar` e `procurar` num arquivo de `integracoes/`, que devolvem `Vec<ItemExterno>`, uma variante em `OrigemExterna` (`modelo/task.rs`), os campos em `FontesDoProjeto` e as chamadas em `entrada.rs` (`buscar_fontes` e `procurar`) e em `integracoes/anexos.rs` (`listar`).
- **Nova análise do projeto:** variante em `Analise` (`analises.rs`), um `Perfil` em `EQUIPE` com skill e schema, e o que fazer com a resposta em `analises::executar`.
- **Mudar o desenho do relatório de regras:** só `relatorio.rs` e `src-tauri/modelos/relatorio.css`. Não precisa rodar a IA de novo: o JSON guardado basta.
- **Nova etapa:** variante em `Etapa` (`modelo/task.rs`), gate em `gates/`, item em `ETAPAS` (`src/nomes.ts`), painel em `src/etapas/` e um `case` em `src/telas/task.ts`.

Detalhes, com o caminho de cada clique pelo código: [`docs/analise.html`](docs/analise.html).

## Limitações conhecidas

- Uma execução por vez (de propósito: simples e previsível), mesmo com uma cópia do código por task.
- O teto de gasto não interrompe uma execução no meio, e não conta o que roda no Copilot.
- A migração destrutiva é achada pelo texto: SQL montado em tempo de execução passa despercebido. O contrato da API segue só os `$ref` do próprio arquivo.
- As notificações do Android compilam com o SDK, mas não foram testadas num celular de verdade. O Android pode atrasar a checagem de 15 minutos para economizar bateria.
- Os avisos no Slack e no Teams foram testados só até o formato da mensagem, sem um canal de verdade.
- Workspaces: do `.code-workspace` do VS Code entram só as pastas deste PC (as remotas ficam de fora), e um workspace não entra dentro de outro.
- Testado no Windows. O código tem os caminhos de Linux/macOS (shell, `kill`), mas não foi rodado lá.
- O QA só prova o que dá para exercitar por fora: sem como escrever um script nem rodar um comando, o critério volta como "não testado".
- Rodar duas vezes pega script instável, mas não um script que confere a coisa errada: vale abrir o de um critério importante.
- O leitor de Markdown cobre o que as specs usam (sem HTML embutido nem imagens).
- Copilot CLI e Copilot no VS Code: sem custo por execução, sem JSON Schema (a resposta é pedida no formato e conferida pelo app) e não testados com uma assinatura de verdade.
- App do celular: só no mesmo Wi-Fi, em HTTP; o APK gerado é de depuração. A leitura do QR code não foi testada com a câmera de um celular de verdade (só o QR gerado e o formato do convite, por teste).
- Manter conectado guarda o endereço com a porta. Se o PC abrir o acesso em outra porta (porque outro programa pegou a 7420), conecte de novo.
- Os widgets do Android foram instalados e registrados no celular, mas o desenho deles na tela inicial não foi conferido.
- As traduções (inglês, espanhol e alemão) foram feitas por IA: revise as frases que importam para você.
- QA com o projeto rodando: numa task com vários projetos, sobe só o comando do projeto principal (numa task de workspace, o do workspace, na pasta dele). No Copilot do VS Code, o navegador é o que o chat tiver: o Crivo não consegue passar o dele.
- O tema Vidro depende do Windows 11 (Mica/Acrílico). Em outro sistema, o fundo fica sem o efeito.
- Sem a moldura do Windows, o menu de layouts de encaixe do Windows 11 (passar o mouse no maximizar) não aparece.
- O app nunca commita nem abre PR: isso é seu.
- Jira e GitHub: só leitura, até 50 itens por fonte, atualização por intervalo (não webhook). O Jira foi testado só com testes de unidade (sem um Jira real aqui); o GitHub, com o `gh` de verdade.
- O relatório de regras de negócio é tão bom quanto o modelo escolhido e o que o código mostra: confira os `arquivo:linha` antes de tomar decisão por ele.

## Licença

[MIT](LICENSE).

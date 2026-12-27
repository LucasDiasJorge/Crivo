/** Os anexos da Constituição: arquivos que dão contexto aos artigos (anexos.rs). */

import { abrirArquivo } from "../acoes/projeto.js";
import { api } from "../api.js";
import { h, tamanho, trocar } from "../dom.js";
import { pastaAtual } from "../estado.js";
import { t } from "../i18n.js";
import type { Anexo, VisaoConstituicao } from "../tipos.js";
import { avisar, tentar } from "./avisos.js";
import { confirmar } from "./dialogo.js";

/** Espelho de `MAXIMO_DE_BYTES` (anexos.rs): recusa aqui, antes de ler e enviar. */
const MAXIMO_DE_BYTES = 10 * 1024 * 1024;

/**
 * Os anexos: escolher arquivos, dizer quando consultar cada um, abrir e remover.
 * Só este cartão se redesenha: o texto ainda não salvo no editor fica como está.
 */
export function cartaoAnexos(iniciais: Anexo[]): HTMLElement {
  const cartao = h("section", { class: "cartao" });
  let anexos = iniciais;

  const atualizar = (c: VisaoConstituicao) => {
    anexos = c.anexos;
    desenhar();
  };

  const anexar = async (arquivos: File[]) => {
    for (const arquivo of arquivos) {
      // Se um falhar, avisa e segue para o próximo.
      await tentar(async () => {
        if (arquivo.size > MAXIMO_DE_BYTES) throw new Error(t("O arquivo {nome} passa de 10 MB.", { nome: arquivo.name }));
        // O Windows não separa maiúsculas de minúsculas nos nomes.
        const existe = anexos.some((a) => a.nome.toLowerCase() === arquivo.name.toLowerCase());
        if (existe && !(await confirmar(t("Substituir {nome}?", { nome: arquivo.name }), t("Já existe um anexo com esse nome. O conteúdo antigo é trocado pelo novo."), t("Substituir")))) return;
        atualizar(await api.anexarNaConstituicao(pastaAtual(), arquivo.name, await emBase64(arquivo)));
        avisar(t("{nome} anexado. Vale a partir da próxima execução.", { nome: arquivo.name }));
      });
    }
  };

  const descrever = (anexo: Anexo, campo: HTMLInputElement) =>
    tentar(async () => {
      const c = await api.descreverAnexo(pastaAtual(), anexo.nome, campo.value);
      // Sem redesenhar: o foco já pode estar em outro campo.
      anexos = c.anexos;
      campo.value = anexos.find((a) => a.nome === anexo.nome)?.descricao ?? "";
    });

  const remover = async (anexo: Anexo) => {
    if (!(await confirmar(t("Remover {nome}?", { nome: anexo.nome }), t("Apaga a cópia que está em .memoria/anexos. O arquivo original não muda."), t("Remover")))) return;
    await tentar(async () => atualizar(await api.removerAnexo(pastaAtual(), anexo.nome)));
  };

  const linha = (anexo: Anexo) => {
    const campo = h("input", {
      type: "text",
      class: "campo-dica",
      value: anexo.descricao,
      maxlength: 200,
      placeholder: t("Quando consultar. Ex.: ao criar ou mudar um endpoint"),
      "aria-label": t("Quando consultar {nome}", { nome: anexo.nome }),
      // Salva ao sair do campo: até lá, a tela não se redesenha.
      oninput: () => campo.toggleAttribute("data-nao-salvo", true),
      onblur: () => campo.toggleAttribute("data-nao-salvo", false),
      onchange: () => descrever(anexo, campo),
    });
    return h(
      "li",
      null,
      h("div", { class: "anexo" }, h("span", { class: "mono" }, anexo.nome), campo),
      h(
        "div",
        { class: "botoes" },
        h("span", { class: "pequeno-texto" }, tamanho(anexo.bytes)),
        h("button", { class: "botao fantasma pequeno", onclick: () => abrirArquivo(anexo.caminho) }, t("Abrir")),
        h("button", { class: "botao fantasma pequeno", onclick: () => remover(anexo) }, t("Remover")),
      ),
    );
  };

  const desenhar = () => {
    // O seletor de arquivos do navegador: funciona também controlando outro PC
    // (o arquivo é deste PC, e o conteúdo vai para o projeto de lá).
    const seletor = h("input", {
      type: "file",
      multiple: true,
      hidden: true,
      onchange: () => anexar([...(seletor.files ?? [])]),
    });
    trocar(
      cartao,
      h("div", { class: "cartao-topo" }, h("span", { class: "rotulo" }, t("Anexos ({length})", { length: anexos.length })), h("span", { class: "caminho" }, t(".memoria/anexos"))),
      h(
        "p",
        { class: "pequeno-texto" },
        t("Arquivos que explicam os artigos: o padrão de API, o guia de estilo, um contrato. Todo agente recebe a lista e lê o que tiver a ver com a task; o conteúdo não gasta tokens nas outras."),
      ),
      anexos.length ? h("ul", { class: "lista" }, anexos.map(linha)) : h("p", { class: "vazio" }, t("Nenhum ainda.")),
      h(
        "div",
        { class: "cartao-topo" },
        h("span", { class: "pequeno-texto" }, t("Texto, PDF ou imagem, até 10 MB cada. Sem segredos: eles ficam em Ambiente e dados.")),
        h("button", { class: "botao secundario", onclick: () => seletor.click() }, t("Anexar arquivos…")),
      ),
      seletor,
    );
  };
  desenhar();
  return cartao;
}

/** O conteúdo do arquivo em base64 (a parte depois da vírgula de uma "data URL"). */
function emBase64(arquivo: File): Promise<string> {
  return new Promise((resolver, rejeitar) => {
    const leitor = new FileReader();
    leitor.onload = () => {
      const url = String(leitor.result);
      // Um arquivo vazio dá "data:" sem vírgula: vai vazio, e o Rust explica.
      resolver(url.includes(",") ? url.slice(url.indexOf(",") + 1) : "");
    };
    leitor.onerror = () => rejeitar(new Error(t("Não consegui ler {nome}.", { nome: arquivo.name })));
    leitor.readAsDataURL(arquivo);
  });
}

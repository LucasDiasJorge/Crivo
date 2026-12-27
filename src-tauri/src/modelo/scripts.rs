//! Os scripts que o Roteirista escreve a seu pedido.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Um script que o Roteirista escreveu a seu pedido, e que só você roda.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct ScriptDaTask {
    /// `inserir-config-da-tela`: é também o nome do arquivo.
    pub nome: String,
    pub titulo: String,
    /// O que ele muda e onde.
    pub descricao: String,
    /// `inserir-config-da-tela.mjs`, em `.memoria/tasks/<id>/scripts/`.
    pub arquivo: String,
    pub argumentos: Vec<ArgumentoScript>,
    /// Os nomes das variáveis de ambiente que ele lê.
    pub variaveis: Vec<String>,
    /// O que saber antes de rodar.
    pub observacao: String,
    /// Sabe mostrar o que faria, sem mudar nada?
    pub simula: bool,
    /// Por que ele não roda (erro de sintaxe, argumento inválido). Vazio = está certo.
    pub problema: String,
    pub criado_em: String,
    pub ultima: Option<ExecucaoScript>,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TipoArgumento {
    #[default]
    Texto,
    Numero,
    /// `true` ou `false`.
    SimNao,
    Escolha,
}

/// Um campo do formulário de um script.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct ArgumentoScript {
    pub nome: String,
    pub descricao: String,
    pub tipo: TipoArgumento,
    pub opcoes: Vec<String>,
    pub padrao: String,
    pub obrigatorio: bool,
}

/// O que aconteceu na última vez que você rodou (ou simulou) um script.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct ExecucaoScript {
    pub em: String,
    pub simulacao: bool,
    /// Os argumentos que você passou.
    pub valores: BTreeMap<String, String>,
    pub ok: bool,
    /// Você parou no meio.
    pub parada: bool,
    pub codigo_saida: Option<i32>,
    /// Final da saída, com os segredos mascarados.
    pub saida: String,
    pub duracao_ms: u64,
}

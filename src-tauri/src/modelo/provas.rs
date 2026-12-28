//! As provas de que a entrega está certa: testes do projeto, revisão, QA e rejects.

use serde::{Deserialize, Serialize};

/// Resultado de rodar o `comando_teste` do projeto.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Verificacao {
    pub comando: String,
    pub ok: bool,
    pub codigo_saida: Option<i32>,
    /// Final da saída (stdout + stderr), cortado para não pesar.
    pub saida: String,
    pub em: String,
    pub duracao_ms: u64,
    /// Cada comando que rodou, quando foi mais de um (testes, lint, tipos…).
    pub partes: Vec<ParteDaVerificacao>,
}

/// Um dos comandos de uma verificação.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct ParteDaVerificacao {
    /// "Tipos", "Lint"… (com mais de um projeto, o nome dele vem na frente).
    pub nome: String,
    pub comando: String,
    pub ok: bool,
    pub codigo_saida: Option<i32>,
    pub duracao_ms: u64,
}

/// O que o Desenvolvedor disse que fez.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct RelatoImplementacao {
    pub resumo: String,
    pub arquivos_alterados: Vec<String>,
    pub testes_rodados: String,
    pub pendencias: Vec<String>,
    /// `true` quando foi uma correção (de verificação, revisão ou QA).
    pub correcao: bool,
    /// `true` quando não é o relato do Desenvolvedor, e sim o que o Conferente leu no
    /// código que a branch já tinha. As pendências são o que falta nos critérios.
    pub da_branch: bool,
    pub em: String,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Severidade {
    /// Bug, critério de aceite violado ou regra do projeto quebrada.
    Bloqueia,
    /// Deveria ser corrigido, mas não impede o merge sozinho.
    Importante,
    /// Melhoria opcional.
    Sugestao,
}

/// O que o dev decidiu sobre um achado do Revisor.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum DecisaoAchado {
    /// Ainda não decidiu.
    #[default]
    Pendente,
    /// Vai corrigir: entra no "Corrigir aceitos".
    Aceito,
    /// Falso positivo ou não vale a pena (com motivo).
    Descartado,
    /// Você mesmo corrigiu: não precisa do Desenvolvedor nem trava o gate.
    Corrigido,
    /// Depende de outra coisa (outro time, mudança de negócio): virou uma
    /// pendência da task e não trava o gate. Veja `Pendencia`.
    Adiado,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Achado {
    /// `R<rodada>-<n>`, ex.: `R1-03`.
    pub id: String,
    pub severidade: Severidade,
    pub arquivo: String,
    pub linha: Option<u32>,
    pub problema: String,
    /// Cenário concreto em que o problema acontece. Achado sem cenário não entra.
    pub cenario: String,
    pub sugestao: String,
    /// Regra do CLAUDE.md, decisão da `.memoria` ou critério (CA-xx) que fere.
    pub regra: String,
    /// A classe do erro (`entrada-sem-validacao`), a mesma em todas as tasks; vazio
    /// se ele só existe nesta. Veja `erros_repetidos.rs`.
    #[serde(default)]
    pub tipo: String,
    /// A regra geral que teria evitado o erro.
    #[serde(default)]
    pub licao: String,
    #[serde(default)]
    pub decisao: DecisaoAchado,
    #[serde(default)]
    pub motivo_descarte: String,
    /// Sua dica para a correção ("use o validador que já existe em X"). Vai
    /// junto com o achado para o Desenvolvedor.
    #[serde(default)]
    pub orientacao: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Revisao {
    pub rodada: u32,
    pub em: String,
    /// 0 a 10.
    pub nota: f64,
    pub resumo: String,
    pub achados: Vec<Achado>,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum StatusCriterio {
    Passou,
    Falhou,
    #[default]
    NaoTestado,
}

/// Uma linha da tabela de evidências: um critério de aceite em uma rodada.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct ResultadoCriterio {
    /// `CA-01`…
    pub id: String,
    /// Texto do critério no momento do teste.
    pub criterio: String,
    pub status: StatusCriterio,
    /// Como foi testado: o comando, o teste automatizado ou o passo manual.
    pub como: String,
    /// A prova: trecho da saída, nome do teste que passou, arquivo:linha.
    pub evidencia: String,
    /// O script de teste que decidiu o resultado (`ca-01.mjs`, em
    /// `.memoria/tasks/<id>/testes/`). Vazio = o QA testou de outro jeito.
    #[serde(default)]
    pub script: String,
    #[serde(default)]
    pub observacao: String,
    /// Sua dica para a correção deste critério (vai para o Desenvolvedor).
    #[serde(default)]
    pub orientacao: String,
    /// O seu ajuste no resultado do QA (conferido à mão, adiado).
    #[serde(default)]
    pub ajuste: AjusteCriterio,
    /// A evidência que você conferiu à mão, ou o motivo do adiamento.
    #[serde(default)]
    pub nota_ajuste: String,
    /// Como uma pessoa repete este teste (os passos, um por linha). Com `script`, basta
    /// rodar o comando dele, e isto vem vazio.
    #[serde(default)]
    pub como_rodar: String,
    /// Passou, mas com isto: o que quem recebe a entrega precisa saber.
    #[serde(default)]
    pub ressalva: String,
    /// Como a linha estava antes de você marcar (veja `fluxo::marcar_criterio`): é o que
    /// "Desfazer" devolve.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub antes_da_marca: Option<Box<ResultadoCriterio>>,
}

/// A sua marca num critério, na tabela do QA.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Marca {
    Passou,
    /// Passou, com uma ressalva: não trava o gate e segue na descrição do PR.
    Ressalva,
    NaoPassou,
    /// Tira a sua marca: volta o que valia antes dela.
    Nenhuma,
}

/// O que vai em "Como foi testado" no critério que você reprovou à mão.
pub const CONFERIDO_A_MAO: &str = "Conferido à mão";

/// O que você decidiu sobre um critério que o QA não aprovou.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum AjusteCriterio {
    /// Vale o que o QA disse.
    #[default]
    Nenhum,
    /// Você conferiu e passou (a evidência fica em `nota_ajuste`).
    ConferidoAMao,
    /// Depende de outra coisa: virou pendência e não trava o gate.
    Adiado,
}

impl ResultadoCriterio {
    /// Ainda precisa de correção? (Reprovado e sem ajuste seu.)
    pub fn precisa_correcao(&self) -> bool {
        self.status != StatusCriterio::Passou && self.ajuste == AjusteCriterio::Nenhum
    }

    /// Passou no teste, ou você conferiu à mão.
    pub fn passou(&self) -> bool {
        match self.ajuste {
            AjusteCriterio::Nenhum => self.status == StatusCriterio::Passou,
            AjusteCriterio::ConferidoAMao => true,
            AjusteCriterio::Adiado => false,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct RodadaQa {
    pub rodada: u32,
    pub em: String,
    pub resultados: Vec<ResultadoCriterio>,
}

/// O que vai em "Como foi testado" no critério que o QA do time rejeitou.
pub const REJEITADO: &str = "Rejeitado pelo QA";

/// Um reject: o QA do time testou a entrega e devolveu. O critério que ele derruba volta
/// a reprovar, com o relato como evidência (veja `fluxo::registrar_reject`).
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Reject {
    /// `RJ1`, `RJ2`…
    pub id: String,
    pub em: String,
    /// O que o QA encontrou.
    pub texto: String,
    /// O critério que ele derrubou (`CA-02`).
    pub criterio: String,
    /// A rodada de QA em que ele entrou.
    pub rodada: u32,
}

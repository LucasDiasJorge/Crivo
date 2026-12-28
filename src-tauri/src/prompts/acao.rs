//! As ações dos agentes: quem faz cada uma e em que etapa.

use serde::{Deserialize, Serialize};

use crate::modelo::{Etapa, Papel};

/// O que o dev pediu para um agente fazer. Cada ação pertence a uma etapa
/// e é feita por um papel.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Acao {
    /// Perguntar sobre o escopo antes de escrever a spec.
    Perguntar,
    Especificar,
    Planejar,
    /// Põe a task em dia com o código que a branch já tem.
    Atualizar,
    Implementar,
    CorrigirVerificacao,
    Revisar,
    CorrigirRevisao,
    Qa,
    /// Testa de novo só os critérios que ainda precisam de correção.
    RetestarQa,
    CorrigirQa,
    Memoria,
    /// Escreve os scripts que você pediu (scripts_da_task.rs).
    Scripts,
}

impl Acao {
    /// Quem faz.
    pub fn papel(self) -> Papel {
        match self {
            Acao::Perguntar => Papel::Entrevistador,
            Acao::Especificar => Papel::Especificador,
            Acao::Planejar => Papel::Planejador,
            Acao::Atualizar => Papel::Conferente,
            Acao::Implementar | Acao::CorrigirVerificacao | Acao::CorrigirRevisao | Acao::CorrigirQa => Papel::Desenvolvedor,
            Acao::Revisar => Papel::Revisor,
            Acao::Qa | Acao::RetestarQa => Papel::Qa,
            Acao::Memoria => Papel::Arquivista,
            Acao::Scripts => Papel::Roteirista,
        }
    }

    /// Em que etapa a ação é permitida. A memória e os scripts só no fim (pedido do dev).
    pub fn etapa(self) -> Etapa {
        match self {
            Acao::Perguntar | Acao::Especificar | Acao::Atualizar => Etapa::Especificar,
            Acao::Planejar => Etapa::Planejar,
            Acao::Implementar | Acao::CorrigirVerificacao => Etapa::Implementar,
            Acao::Revisar | Acao::CorrigirRevisao => Etapa::Revisar,
            Acao::Qa | Acao::RetestarQa | Acao::CorrigirQa => Etapa::Qa,
            Acao::Memoria | Acao::Scripts => Etapa::Concluida,
        }
    }

    /// A ação pode rodar nesta etapa? Os testes do projeto podem falhar depois de uma
    /// correção em Revisar ou no QA: corrigir não obriga a voltar para Implementar. E o
    /// código da branch pode crescer até o fim do Implementar.
    pub fn vale_em(self, etapa: Etapa) -> bool {
        match self {
            Acao::Atualizar => etapa <= Etapa::Implementar,
            Acao::CorrigirVerificacao => (Etapa::Implementar..=Etapa::Qa).contains(&etapa),
            _ => etapa == self.etapa(),
        }
    }

    /// Identificador gravado no registro de execuções.
    pub fn id(self) -> &'static str {
        match self {
            Acao::Perguntar => "perguntar",
            Acao::Especificar => "especificar",
            Acao::Planejar => "planejar",
            Acao::Atualizar => "atualizar",
            Acao::Implementar => "implementar",
            Acao::CorrigirVerificacao => "corrigir_verificacao",
            Acao::Revisar => "revisar",
            Acao::CorrigirRevisao => "corrigir_revisao",
            Acao::Qa => "qa",
            Acao::RetestarQa => "retestar_qa",
            Acao::CorrigirQa => "corrigir_qa",
            Acao::Memoria => "memoria",
            Acao::Scripts => "scripts",
        }
    }

    /// O diff entra no prompt?
    pub fn precisa_diff(self) -> bool {
        matches!(self, Acao::Atualizar | Acao::Revisar | Acao::Memoria)
    }
}

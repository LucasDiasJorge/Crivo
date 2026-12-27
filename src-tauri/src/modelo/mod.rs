//! Os tipos de dados do app: o que fica gravado em `.memoria/` e o que vai para o front.
//!
//! Só dados aqui, sem E/S e quase sem lógica. Cada `struct` deriva:
//! - `Serialize`/`Deserialize` (serde): vira JSON no disco e na ponte com o front;
//! - `Clone`: para copiar quando preciso (são dados pequenos);
//! - `Debug`: para `{:?}` em logs e testes.
//!
//! O espelho destes tipos no TypeScript fica em `src/tipos.ts`. Mudou um campo
//! aqui? Mude lá também.
//!
//! `#[serde(default)]` em uma struct faz o campo que falta no JSON ganhar o valor
//! de `Default`. É o que deixa um `estado.json` antigo continuar abrindo depois
//! que um campo novo é criado.

mod config;
mod conversa;
mod provas;
mod scripts;
mod task;

pub use config::*;
pub use conversa::*;
pub use provas::*;
pub use scripts::*;
pub use task::*;

/// Data e hora local agora, em RFC 3339. Todas as datas do app saem daqui,
/// então comparar duas como texto (`a > b`) dá a ordem certa.
pub fn agora() -> String {
    chrono::Local::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, false)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn etapas_andam_nos_dois_sentidos() {
        let vizinhas = |etapa, pequena| {
            let t = Task { etapa, pequena, ..Default::default() };
            (t.etapa_anterior(), t.proxima_etapa())
        };
        assert_eq!(vizinhas(Etapa::Especificar, false), (None, Some(Etapa::Planejar)));
        assert_eq!(vizinhas(Etapa::Implementar, false), (Some(Etapa::Planejar), Some(Etapa::Revisar)));
        assert_eq!(vizinhas(Etapa::Concluida, false), (Some(Etapa::Qa), None));
        // A pequena não tem Planejar.
        assert_eq!(vizinhas(Etapa::Especificar, true), (None, Some(Etapa::Implementar)));
        assert_eq!(vizinhas(Etapa::Implementar, true), (Some(Etapa::Especificar), Some(Etapa::Revisar)));
    }

    #[test]
    fn proposta_grava_com_o_campo_tipo() {
        let p = Proposta::Plano { texto: "x".into() };
        let json = serde_json::to_string(&p).unwrap();
        assert_eq!(json, r#"{"tipo":"plano","texto":"x"}"#);
    }

    #[test]
    fn task_antiga_sem_campos_novos_ainda_abre() {
        // Um estado.json mínimo: o resto vem do Default graças ao #[serde(default)].
        let t: Task = serde_json::from_str(r#"{"id":"001-a","titulo":"A"}"#).unwrap();
        assert_eq!(t.etapa, Etapa::Especificar);
        assert!(t.revisoes.is_empty());
        assert!(t.perguntas.is_empty() && t.rejects.is_empty() && t.tags.is_empty() && t.raciocinios.is_empty());
    }

    #[test]
    fn pergunta_repetida_ou_vazia_nao_entra() {
        let mut t = Task::default();
        assert!(t.nova_pergunta(Papel::Entrevistador, "Quem pode\n  aprovar?", "muda a permissão", vec!["Só o admin".into(), "  ".into()]));
        assert_eq!((t.perguntas[0].id.as_str(), t.perguntas[0].texto.as_str()), ("Q1", "Quem pode aprovar?"));
        assert_eq!(t.perguntas[0].opcoes, vec!["Só o admin"]);
        assert!(!t.nova_pergunta(Papel::Planejador, "quem pode aprovar?", "", vec![]), "a mesma pergunta, de outro agente");
        assert!(!t.nova_pergunta(Papel::Planejador, "  ", "", vec![]));
        assert!(t.nova_pergunta(Papel::Planejador, "E se falhar?", "", vec![]));
        assert_eq!(t.perguntas[1].id, "Q2");
        assert_eq!(t.perguntas_abertas(), 2);
    }
}

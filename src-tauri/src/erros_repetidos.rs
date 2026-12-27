//! O mesmo erro em várias tasks é sinal de que falta uma regra.
//!
//! O Revisor dá a cada achado um `tipo` (o nome da classe do erro) e uma `licao`
//! (a regra que o evitaria). Aqui o app só conta, sem gastar IA: um tipo que
//! apareceu em `MINIMO_DE_TASKS` tasks vira a sugestão de um artigo para a
//! Constituição. Quem decide é você, e a decisão fica guardada: aceito ou não, o
//! tipo não é sugerido de novo.
//!
//! Não contam os achados que você descartou nem os que já citam a Constituição.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::armazem;
use crate::erro::Resultado;
use crate::modelo::DecisaoAchado;

/// Em quantas tasks diferentes o erro precisa aparecer.
pub const MINIMO_DE_TASKS: usize = 3;

/// Quantos tipos vão no prompt do Revisor, para ele repetir o nome em vez de criar outro.
const TIPOS_NO_PROMPT: usize = 40;

/// Um erro que já apareceu em várias tasks e a regra que o evitaria.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct ErroRepetido {
    pub tipo: String,
    /// O artigo sugerido (dá para mudar antes de aceitar).
    pub regra: String,
    /// Um caso por task, do mais novo para o mais antigo.
    pub casos: Vec<Caso>,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Caso {
    pub task: String,
    pub titulo: String,
    pub problema: String,
}

/// O que você já decidiu (`.memoria/erros-repetidos.json`).
#[derive(Serialize, Deserialize, Default)]
struct Decididos {
    tipos: BTreeSet<String>,
}

fn arquivo(projeto: &Path) -> PathBuf {
    armazem::pasta_memoria(projeto).join("erros-repetidos.json")
}

fn ler_decididos(projeto: &Path) -> Decididos {
    serde_json::from_str(&armazem::ler_ou_vazio(&arquivo(projeto))).unwrap_or_default()
}

/// O tipo como fica guardado: `Entrada sem validação` → `entrada-sem-validacao`.
pub fn normalizar_tipo(tipo: &str) -> String {
    if tipo.trim().is_empty() { String::new() } else { armazem::slug(tipo) }
}

/// Todos os tipos que contam, com os casos de cada um.
fn por_tipo(projeto: &Path) -> Vec<ErroRepetido> {
    // Só o que interessa de cada task: o resto do estado.json nem vira objeto.
    #[derive(Deserialize)]
    struct TaskLeve {
        id: String,
        titulo: String,
        #[serde(default)]
        revisoes: Vec<RevisaoLeve>,
    }
    #[derive(Deserialize)]
    struct RevisaoLeve {
        achados: Vec<AchadoLeve>,
    }
    #[derive(Deserialize)]
    struct AchadoLeve {
        #[serde(default)]
        tipo: String,
        #[serde(default)]
        licao: String,
        problema: String,
        #[serde(default)]
        regra: String,
        #[serde(default)]
        decisao: DecisaoAchado,
    }

    let mut tipos: Vec<ErroRepetido> = Vec::new();
    for t in armazem::listar_so::<TaskLeve>(projeto) {
        // A última rodada primeiro: a lição mais nova é a que vale.
        for a in t.revisoes.into_iter().rev().flat_map(|r| r.achados) {
            if a.tipo.is_empty() || a.decisao == DecisaoAchado::Descartado || crate::spec::normalizar(&a.regra).starts_with("constituicao") {
                continue;
            }
            let i = tipos.iter().position(|e| e.tipo == a.tipo).unwrap_or_else(|| {
                tipos.push(ErroRepetido { tipo: a.tipo.clone(), regra: String::new(), casos: Vec::new() });
                tipos.len() - 1
            });
            let erro = &mut tipos[i];
            if erro.regra.is_empty() {
                erro.regra = a.licao;
            }
            if erro.casos.iter().all(|c| c.task != t.id) {
                erro.casos.push(Caso { task: t.id.clone(), titulo: t.titulo.clone(), problema: a.problema });
            }
        }
    }
    tipos.sort_by_key(|e| std::cmp::Reverse(e.casos.len())); // estável: no empate, o mais novo
    tipos
}

/// Os erros que já merecem uma regra e que você ainda não decidiu.
pub fn repetidos(projeto: &Path) -> Vec<ErroRepetido> {
    let decididos = ler_decididos(projeto).tipos;
    por_tipo(projeto).into_iter().filter(|e| e.casos.len() >= MINIMO_DE_TASKS && !decididos.contains(&e.tipo)).collect()
}

/// Os que apareceram nesta task e também em outras.
pub fn da_task(projeto: &Path, id: &str) -> Vec<ErroRepetido> {
    repetidos(projeto).into_iter().filter(|e| e.casos.iter().any(|c| c.task == id)).collect()
}

/// Os nomes já usados neste projeto, os mais comuns primeiro.
pub fn tipos_usados(projeto: &Path) -> Vec<String> {
    por_tipo(projeto).into_iter().take(TIPOS_NO_PROMPT).map(|e| e.tipo).collect()
}

/// Guarda que este tipo já foi decidido (virou artigo ou não é regra).
pub fn decidir(projeto: &Path, tipo: &str) -> Resultado<()> {
    let mut decididos = ler_decididos(projeto);
    decididos.tipos.insert(normalizar_tipo(tipo));
    armazem::gravar(&arquivo(projeto), &serde_json::to_string_pretty(&decididos)?)
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::modelo::{Achado, Revisao, Severidade, Task};

    fn achado(tipo: &str, licao: &str, regra: &str, decisao: DecisaoAchado) -> Achado {
        Achado {
            id: "R1-01".into(),
            severidade: Severidade::Importante,
            arquivo: "a.ts".into(),
            linha: None,
            problema: format!("problema de {tipo}"),
            cenario: "c".into(),
            sugestao: String::new(),
            regra: regra.into(),
            tipo: tipo.into(),
            licao: licao.into(),
            decisao,
            motivo_descarte: String::new(),
            orientacao: String::new(),
        }
    }

    #[test]
    fn conta_tasks_diferentes_e_para_quando_voce_decide() {
        let dir = std::env::temp_dir().join(format!("tfl-repetidos-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        crate::projeto::preparar(&dir, false).unwrap();
        let revisada = |n: u32, rodadas: Vec<Vec<Achado>>| {
            let revisoes = rodadas.into_iter().map(|achados| Revisao { rodada: 1, em: String::new(), nota: 8.0, resumo: String::new(), achados }).collect();
            armazem::gravar_task(&dir, &Task { id: format!("{n:03}-t"), titulo: format!("Task {n}"), revisoes, ..Default::default() }).unwrap();
        };
        use DecisaoAchado::{Aceito, Descartado, Pendente};
        revisada(1, vec![vec![achado("entrada-sem-validacao", "Lição antiga.", "", Aceito)]]);
        // Duas vezes na mesma task contam uma.
        revisada(2, vec![vec![achado("entrada-sem-validacao", "Valide.", "", Aceito)], vec![achado("entrada-sem-validacao", "Valide a entrada.", "", Pendente)]]);
        assert!(repetidos(&dir).is_empty(), "só duas tasks");

        // Descartado e artigo que já existe não contam.
        revisada(3, vec![vec![achado("entrada-sem-validacao", "x", "", Descartado), achado("consulta-concatenada", "y", "Constituição A1", Aceito)]]);
        assert!(repetidos(&dir).is_empty());

        revisada(4, vec![vec![achado("entrada-sem-validacao", "Toda entrada é validada.", "CLAUDE.md", Aceito)]]);
        let r = repetidos(&dir);
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].regra, "Toda entrada é validada.", "a lição da task mais nova");
        assert_eq!(r[0].casos.iter().map(|c| c.task.as_str()).collect::<Vec<_>>(), ["004-t", "002-t", "001-t"]);
        assert_eq!(tipos_usados(&dir), ["entrada-sem-validacao"]);

        decidir(&dir, "Entrada sem validação").unwrap();
        assert!(repetidos(&dir).is_empty());
        assert_eq!(tipos_usados(&dir).len(), 1, "o nome continua no prompt");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

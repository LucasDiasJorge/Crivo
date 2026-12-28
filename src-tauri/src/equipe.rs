//! A equipe: os "agentes" de IA, cada um com um papel fechado.
//!
//! Um agente é a combinação de:
//! - uma **skill** (o prompt do papel, em `skills/<nome>.md`);
//! - um **schema** (o formato JSON da resposta, em `schemas/<nome>.json`);
//! - as **ferramentas** que ele pode usar (o Revisor não edita código, por exemplo);
//! - o **modelo** padrão (ajustável por projeto, como a ferramenta).
//!
//! Os nove primeiros trabalham nas etapas da task. Os dois últimos trabalham no
//! projeto (tela "Análises do projeto", em `analises.rs`).
//!
//! Os arquivos de skill e schema são embutidos no binário com `include_str!`:
//! o app funciona sem nenhum arquivo extra. O projeto pode sobrescrever a skill
//! criando `.memoria/skills/<nome>.md` (botão "Personalizar" na tela Equipe).

use serde::Serialize;

use crate::modelo::{ConfigAgente, ConfigProjeto, Papel};

/// Regras que valem para todos os agentes (anti-"AI slop").
pub const REGRAS: &str = include_str!("../skills/_regras.md");
/// As regras 7 e 8: explicar a solução e contar o andamento. À parte porque o trabalho sai
/// sem elas (`Pedido::sem_o_estudo`).
pub const ESTUDO: &str = include_str!("../skills/_estudo.md");
/// O campo da resposta que a regra 7 pede.
pub const CAMPO_DO_ESTUDO: &str = "explicacao";

/// Perfil fixo de um agente. `&'static str` = texto que vive o programa
/// inteiro (está dentro do binário), então não precisa de `String`.
pub struct Perfil {
    pub papel: Papel,
    pub nome: &'static str,
    /// Prefixo dos artigos próprios do agente (DEV1, QA2…).
    pub prefixo: &'static str,
    pub descricao: &'static str,
    /// Nome do arquivo da skill, sem `.md` (também o nome do override no projeto).
    pub skill: &'static str,
    pub skill_padrao: &'static str,
    pub schema: &'static str,
    /// Ferramentas do Claude Code disponíveis (`--tools`). Menos ferramentas =
    /// menos tokens de definição e menos chance de sair do papel.
    pub ferramentas: &'static [&'static str],
    /// Pode alterar arquivos do projeto?
    pub edita_codigo: bool,
    pub modelo_padrao: &'static str,
    /// Recebe as variáveis de ambiente no processo? Só quem roda testes (Dev e QA):
    /// quanto menos processos com os segredos, melhor.
    pub recebe_ambiente: bool,
}

/// Comandos que nenhum agente pode rodar, nunca (`--disallowedTools`).
/// O Git é do dev: o app só lê (veja `git.rs`).
pub const PROIBIDOS: &[&str] = &[
    "Bash(git commit:*)",
    "Bash(git push:*)",
    "Bash(git checkout:*)",
    "Bash(git switch:*)",
    "Bash(git reset:*)",
    "Bash(git rebase:*)",
    "Bash(git merge:*)",
    "Bash(git stash:*)",
    "Bash(git clean:*)",
    "Bash(rm -rf:*)",
];

/// A equipe inteira, na ordem em que aparece no fluxo.
pub const EQUIPE: [Perfil; 11] = [
    Perfil {
        papel: Papel::Entrevistador,
        nome: "Entrevistador",
        prefixo: "ENT",
        descricao: "Antes da spec, pergunta o que falta decidir no escopo: limites, casos de borda, dados e integrações.",
        skill: "perguntar",
        skill_padrao: include_str!("../skills/perguntar.md"),
        schema: include_str!("../schemas/perguntar.json"),
        ferramentas: &["Read", "Glob", "Grep"],
        edita_codigo: false,
        modelo_padrao: "sonnet",
        recebe_ambiente: false,
    },
    Perfil {
        papel: Papel::Especificador,
        nome: "Especificador",
        prefixo: "ESP",
        descricao: "Transforma o seu rascunho em uma spec SDD: objetivo, critérios testáveis, fora do escopo e perguntas.",
        skill: "especificar",
        skill_padrao: include_str!("../skills/especificar.md"),
        schema: include_str!("../schemas/especificar.json"),
        ferramentas: &["Read", "Glob", "Grep"],
        edita_codigo: false,
        modelo_padrao: "sonnet",
        recebe_ambiente: false,
    },
    Perfil {
        papel: Papel::Planejador,
        nome: "Planejador",
        prefixo: "PLA",
        descricao: "Lê a spec e o código e propõe o plano: arquivos, abordagem e como testar cada critério.",
        skill: "planejar",
        skill_padrao: include_str!("../skills/planejar.md"),
        schema: include_str!("../schemas/planejar.json"),
        ferramentas: &["Read", "Glob", "Grep"],
        edita_codigo: false,
        modelo_padrao: "sonnet",
        recebe_ambiente: false,
    },
    Perfil {
        papel: Papel::Conferente,
        nome: "Conferente",
        prefixo: "CON",
        descricao: "Quando já há código na branch: lê o diff e propõe, de uma vez, a spec, o plano e o que falta em cada critério.",
        skill: "atualizar",
        skill_padrao: include_str!("../skills/atualizar.md"),
        schema: include_str!("../schemas/atualizar.json"),
        ferramentas: &["Read", "Glob", "Grep"],
        edita_codigo: false,
        modelo_padrao: "sonnet",
        recebe_ambiente: false,
    },
    Perfil {
        papel: Papel::Desenvolvedor,
        nome: "Desenvolvedor",
        prefixo: "DEV",
        descricao: "Implementa o plano e corrige o que a verificação, a revisão ou o QA apontarem. Nunca commita.",
        skill: "implementar",
        skill_padrao: include_str!("../skills/implementar.md"),
        schema: include_str!("../schemas/implementar.json"),
        ferramentas: &["Read", "Glob", "Grep", "Edit", "Write", "Bash"],
        edita_codigo: true,
        modelo_padrao: "sonnet",
        recebe_ambiente: true,
    },
    Perfil {
        papel: Papel::Revisor,
        nome: "Revisor",
        prefixo: "REV",
        descricao: "Code review do diff contra a spec, o CLAUDE.md e as decisões da .memoria. Só achados com cenário de falha.",
        skill: "revisar",
        skill_padrao: include_str!("../skills/revisar.md"),
        schema: include_str!("../schemas/revisar.json"),
        ferramentas: &["Read", "Glob", "Grep"],
        edita_codigo: false,
        modelo_padrao: "opus",
        recebe_ambiente: false,
    },
    Perfil {
        papel: Papel::Qa,
        nome: "QA",
        prefixo: "QA",
        descricao: "Escreve um script determinístico para cada critério de aceite. O app roda os scripts e monta a tabela de evidências.",
        skill: "qa",
        skill_padrao: include_str!("../skills/qa.md"),
        schema: include_str!("../schemas/qa.json"),
        ferramentas: &["Read", "Glob", "Grep", "Bash"],
        edita_codigo: false,
        modelo_padrao: "sonnet",
        recebe_ambiente: true,
    },
    Perfil {
        papel: Papel::Arquivista,
        nome: "Arquivista",
        prefixo: "ARQ",
        descricao: "No fim da task, e só se você pedir: propõe decisões e aprendizados para a memória do projeto.",
        skill: "memoria",
        skill_padrao: include_str!("../skills/memoria.md"),
        schema: include_str!("../schemas/memoria.json"),
        ferramentas: &["Read", "Glob", "Grep"],
        edita_codigo: false,
        modelo_padrao: "haiku",
        recebe_ambiente: false,
    },
    Perfil {
        papel: Papel::Roteirista,
        nome: "Roteirista",
        prefixo: "ROT",
        descricao: "No fim da task, e só se você pedir: escreve scripts com argumentos (insert de configuração, ajuste no banco). Só você roda.",
        skill: "scripts",
        skill_padrao: include_str!("../skills/scripts.md"),
        schema: include_str!("../schemas/scripts.json"),
        // Sem Bash e sem o ambiente: não tem como rodar o que escreveu no seu banco.
        ferramentas: &["Read", "Glob", "Grep"],
        edita_codigo: false,
        modelo_padrao: "sonnet",
        recebe_ambiente: false,
    },
    Perfil {
        papel: Papel::Harness,
        nome: "Engenheiro de harness",
        prefixo: "HAR",
        descricao: "Prepara o projeto para a IA: CLAUDE.md, permissões, arquivos protegidos e o baseline (build, testes, lint) rodado de verdade.",
        skill: "harness",
        skill_padrao: include_str!("../skills/harness.md"),
        schema: include_str!("../schemas/harness.json"),
        // Bash para rodar build/test/lint. Não edita: só propõe.
        ferramentas: &["Read", "Glob", "Grep", "Bash"],
        edita_codigo: false,
        modelo_padrao: "sonnet",
        recebe_ambiente: true,
    },
    Perfil {
        papel: Papel::Analista,
        nome: "Analista de negócio",
        prefixo: "NEG",
        descricao: "Mapeia os fluxos principais e as regras de negócio de cada etapa do código e gera o relatório HTML com os fluxogramas.",
        skill: "regras-de-negocio",
        skill_padrao: include_str!("../skills/regras-de-negocio.md"),
        schema: include_str!("../schemas/regras-de-negocio.json"),
        ferramentas: &["Read", "Glob", "Grep"],
        edita_codigo: false,
        modelo_padrao: "sonnet",
        recebe_ambiente: false,
    },
];

/// O perfil de um papel. `&'static` porque `EQUIPE` é uma constante global.
pub fn perfil(papel: Papel) -> &'static Perfil {
    EQUIPE.iter().find(|p| p.papel == papel).expect("todo Papel tem um Perfil em EQUIPE")
}

/// A configuração efetiva: a do projeto, ou a padrão do perfil.
pub fn config_de(papel: Papel, config: &ConfigProjeto) -> ConfigAgente {
    let p = perfil(papel);
    config.equipe.get(&papel).cloned().unwrap_or_else(|| ConfigAgente {
        modelo: p.modelo_padrao.into(),
        ..Default::default()
    })
}

/// O bloco do prompt de sistema com os artigos próprios do agente.
/// Vazio se ele não tem nenhum.
pub fn texto_do_agente(perfil: &Perfil, artigos: &[String]) -> String {
    let artigos: Vec<&str> = artigos.iter().map(|a| a.trim()).filter(|a| !a.is_empty()).collect();
    if artigos.is_empty() {
        return String::new();
    }
    let mut t = format!("# Constituição do {} (vale depois da Constituição do projeto e antes da skill)\n\n", perfil.nome);
    for (i, artigo) in artigos.iter().enumerate() {
        t.push_str(&format!("- **{}{}.** {artigo}\n", perfil.prefixo, i + 1));
    }
    t
}

/// O que a tela Equipe mostra de cada agente.
#[derive(Serialize, Clone, Debug)]
pub struct VisaoAgente {
    pub papel: Papel,
    pub nome: String,
    pub descricao: String,
    pub ferramentas: Vec<String>,
    pub edita_codigo: bool,
    pub config: ConfigAgente,
    /// O projeto tem a própria versão da skill em `.memoria/skills/`?
    pub skill_personalizada: bool,
    pub arquivo_skill: String,
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn todo_schema_e_json_valido() {
        for p in &EQUIPE {
            let v: serde_json::Value = serde_json::from_str(p.schema).unwrap_or_else(|e| panic!("schema de {}: {e}", p.nome));
            assert_eq!(v["type"], "object", "schema de {} precisa ser um objeto", p.nome);
        }
    }

    #[test]
    fn quem_trabalha_nas_etapas_pergunta_e_conta_como_pensou() {
        // Do Entrevistador ao QA, a resposta tem os campos `perguntas` e `explicacao`,
        // obrigatórios (o agente precisa pensar neles). O Arquivista, o Roteirista
        // (a dúvida dele vira argumento) e as análises não têm.
        for campo in ["perguntas", CAMPO_DO_ESTUDO] {
            for p in &EQUIPE {
                let v: serde_json::Value = serde_json::from_str(p.schema).unwrap();
                let tem = !matches!(p.papel, Papel::Arquivista | Papel::Roteirista | Papel::Harness | Papel::Analista);
                assert_eq!(v["properties"][campo].is_object(), tem, "{campo}: {}", p.nome);
                assert_eq!(v["required"].as_array().unwrap().iter().any(|r| r == campo), tem, "{campo}: {}", p.nome);
            }
            assert!([REGRAS, ESTUDO].concat().contains(&format!("`{campo}`")));
        }
    }

    #[test]
    fn o_raciocinio_pede_o_que_a_task_guarda() {
        // O mesmo campo em todos os schemas que o têm, com os nomes de `modelo::Explicacao`.
        let campo = |p: &Perfil| serde_json::from_str::<serde_json::Value>(p.schema).unwrap()["properties"][CAMPO_DO_ESTUDO].clone();
        let guardado = serde_json::to_value(crate::modelo::Explicacao { alternativas: vec![Default::default()], estudar: vec![Default::default()], ..Default::default() }).unwrap();
        let nomes = |v: &serde_json::Value| v.as_object().unwrap().keys().cloned().collect::<Vec<_>>();
        let primeiro = campo(&EQUIPE[0]);
        assert_eq!(nomes(&primeiro["properties"]), nomes(&guardado));
        for lista in ["alternativas", "estudar"] {
            assert_eq!(nomes(&primeiro["properties"][lista]["items"]["properties"]), nomes(&guardado[lista][0]), "{lista}");
        }
        for p in EQUIPE.iter().filter(|p| !campo(p).is_null()) {
            assert_eq!(campo(p), primeiro, "{}", p.nome);
        }
    }

    #[test]
    fn so_o_desenvolvedor_edita() {
        for p in &EQUIPE {
            let tem_edicao = p.ferramentas.contains(&"Edit") || p.ferramentas.contains(&"Write");
            assert_eq!(tem_edicao, p.edita_codigo, "{}", p.nome);
            assert_eq!(p.edita_codigo, p.papel == Papel::Desenvolvedor);
        }
    }

    #[test]
    fn so_quem_roda_testes_recebe_o_ambiente() {
        // Quem tem o terminal (Bash) roda os testes e precisa das variáveis;
        // ninguém mais as recebe (Dev, QA e o Engenheiro de harness).
        for p in &EQUIPE {
            assert_eq!(p.recebe_ambiente, p.ferramentas.contains(&"Bash"), "{}", p.nome);
        }
        assert!(perfil(Papel::Harness).recebe_ambiente);
    }

    #[test]
    fn artigos_do_agente_levam_o_prefixo_do_papel() {
        let t = texto_do_agente(perfil(Papel::Qa), &["Teste valores-limite.".into(), "  ".into()]);
        assert!(t.contains("Constituição do QA"));
        assert!(t.contains("**QA1.** Teste valores-limite."));
        assert!(!t.contains("QA2"), "artigo vazio não conta");
        assert!(texto_do_agente(perfil(Papel::Qa), &[]).is_empty());
    }

    #[test]
    fn config_do_projeto_vence_o_padrao() {
        let mut c = ConfigProjeto::default();
        assert_eq!(config_de(Papel::Revisor, &c).modelo, "opus");
        c.equipe.insert(Papel::Revisor, ConfigAgente { modelo: "sonnet".into(), ..Default::default() });
        assert_eq!(config_de(Papel::Revisor, &c).modelo, "sonnet");
    }
}

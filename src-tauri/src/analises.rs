//! Análises do projeto (fora das tasks): o **harness** e o relatório de
//! **regras de negócio**.
//!
//! - Harness (Engenheiro de harness): o que o projeto precisa para a IA
//!   trabalhar nele com segurança: CLAUDE.md, permissões do Claude Code,
//!   arquivos protegidos e o comando de teste, com o baseline (build, testes,
//!   lint) rodado de verdade. Fica como **proposta**: você aplica o que quiser.
//! - Regras de negócio (Analista de negócio): os fluxos principais, as regras de
//!   cada etapa, riscos e pontos positivos. O app monta o HTML (relatorio.rs) e
//!   guarda o JSON, que passa a ir para o Especificador, o Planejador, o Revisor
//!   e o QA (bloco "Regras de negócio do projeto").
//!
//! Arquivos (todos na `.memoria`):
//!   harness.json                 a última proposta e se/quando foi aplicada
//!   regras-de-negocio.json       o conteúdo (fonte do HTML e do prompt)
//!   regras-de-negocio.html       o relatório para ler e compartilhar

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::ambiente;
use crate::armazem;
use crate::claude::Pedido;
use crate::constituicao;
use crate::equipe;
use crate::erro::Resultado;
use crate::ferramentas;
use crate::modelo::{agora, Ferramenta, Papel};
use crate::projeto::MODELO_CONSTITUICAO;
use crate::regra;
use crate::relatorio::{self, RelatorioDeNegocio};
use crate::spec;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Analise {
    Harness,
    RegrasDeNegocio,
}

impl Analise {
    pub fn papel(self) -> Papel {
        match self {
            Analise::Harness => Papel::Harness,
            Analise::RegrasDeNegocio => Papel::Analista,
        }
    }
    fn id(self) -> &'static str {
        match self {
            Analise::Harness => "harness",
            Analise::RegrasDeNegocio => "regras-de-negocio",
        }
    }
}

// --- O harness proposto (espelho de schemas/harness.json) ------------------

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Comandos {
    pub build: String,
    pub testar: String,
    pub rodar: String,
    pub lint: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct ResultadoBaseline {
    pub comando: String,
    /// passou | falhou | nao_rodado
    pub resultado: String,
    pub evidencia: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Permissoes {
    pub permitir: Vec<String>,
    pub negar: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct PropostaHarness {
    pub resumo: String,
    pub stack: String,
    pub comandos: Comandos,
    pub baseline: Vec<ResultadoBaseline>,
    pub claude_md: String,
    pub permissoes: Permissoes,
    pub protegidos: Vec<String>,
    pub observacoes: Vec<String>,
}

/// Quem rodou, quando e quanto custou.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Registro {
    pub em: String,
    pub ferramenta: Ferramenta,
    pub modelo: String,
    pub custo_usd: f64,
    pub tokens: u64,
    pub duracao_ms: u64,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct HarnessSalvo {
    pub proposta: PropostaHarness,
    pub registro: Registro,
    /// Quando e o que foi aplicado (vazio = ainda é só proposta).
    pub aplicado_em: String,
    pub aplicado: Vec<String>,
}

#[derive(Serialize, Clone, Debug, Default)]
pub struct ResumoRegras {
    pub em: String,
    pub titulo: String,
    pub fluxos: usize,
    pub regras: usize,
    pub atencao_alta: usize,
    /// Caminho relativo do HTML.
    pub html: String,
}

/// O que a tela do projeto mostra das análises.
#[derive(Serialize, Clone, Debug, Default)]
pub struct VisaoAnalises {
    pub harness: Option<HarnessSalvo>,
    pub regras: Option<ResumoRegras>,
}

/// O que aplicar do harness (cada parte é um checkbox na tela).
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct PartesHarness {
    pub claude_md: bool,
    pub permissoes: bool,
    pub comando_teste: bool,
    pub protegidos: bool,
}

fn arquivo_harness(projeto: &Path) -> PathBuf {
    armazem::pasta_memoria(projeto).join("harness.json")
}
pub fn arquivo_regras_json(projeto: &Path) -> PathBuf {
    armazem::pasta_memoria(projeto).join("regras-de-negocio.json")
}
pub fn arquivo_regras_html(projeto: &Path) -> PathBuf {
    armazem::pasta_memoria(projeto).join("regras-de-negocio.html")
}

/// O relatório de regras salvo, se houver.
pub fn ler_relatorio(projeto: &Path) -> Option<RelatorioDeNegocio> {
    serde_json::from_str(&armazem::ler_ou_vazio(&arquivo_regras_json(projeto))).ok()
}

pub fn ler(projeto: &Path) -> VisaoAnalises {
    let harness = serde_json::from_str::<HarnessSalvo>(&armazem::ler_ou_vazio(&arquivo_harness(projeto))).ok();
    let regras = ler_relatorio(projeto).map(|r| {
        let em = std::fs::metadata(arquivo_regras_json(projeto))
            .and_then(|m| m.modified())
            .map(|t| chrono::DateTime::<chrono::Local>::from(t).to_rfc3339_opts(chrono::SecondsFormat::Secs, false))
            .unwrap_or_default();
        ResumoRegras {
            em,
            titulo: r.titulo.clone(),
            fluxos: r.fluxos.len(),
            regras: r.total_de_regras(),
            atencao_alta: r.atencao.iter().filter(|a| a.gravidade == "alta").count(),
            html: ".memoria/regras-de-negocio.html".into(),
        }
    });
    VisaoAnalises { harness, regras }
}

// ---------------------------------------------------------------------------
// Rodar
// ---------------------------------------------------------------------------

/// A mensagem com o contexto do projeto para cada análise.
fn mensagem(projeto: &Path, analise: Analise, instrucao: &str) -> String {
    let config = armazem::ler_config(projeto);
    let nome = projeto.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let mut m = format!("# Projeto {nome}\n\nPasta: `{}`\nComando de teste configurado: `{}`\n\n", projeto.display(), if config.comando_teste.is_empty() { "nenhum" } else { &config.comando_teste });
    let decisoes: Vec<String> = armazem::ler_ou_vazio(&armazem::arquivo_decisoes(projeto)).lines().filter_map(|l| l.strip_prefix("## ").map(str::to_string)).collect();
    if !decisoes.is_empty() {
        m.push_str(&format!("Decisões registradas: {}\n\n", decisoes.join(" · ")));
    }
    match analise {
        Analise::Harness => {
            let atual = armazem::ler_ou_vazio(&projeto.join("CLAUDE.md"));
            m.push_str(&format!("## CLAUDE.md atual\n\n```markdown\n{}\n```\n\n", if atual.trim().is_empty() { "(não existe)" } else { atual.trim() }));
            let settings = armazem::ler_ou_vazio(&projeto.join(".claude").join("settings.json"));
            if !settings.trim().is_empty() {
                m.push_str(&format!("## .claude/settings.json atual\n\n```json\n{}\n```\n\n", settings.trim()));
            }
            let c = constituicao::analisar(&armazem::ler_ou_vazio(&armazem::arquivo_constituicao(projeto)));
            if !c.protegidos.is_empty() {
                m.push_str(&format!("Arquivos já protegidos: {}\n\n", c.protegidos.join(", ")));
            }
            m.push_str("## Pedido\n\nMonte o harness deste projeto seguindo a sua skill. Rode o build, os testes e o lint de verdade.\n");
        }
        Analise::RegrasDeNegocio => {
            m.push_str("## Pedido\n\nMapeie os fluxos principais e as regras de negócio de cada etapa, seguindo a sua skill.\n");
        }
    }
    if !instrucao.trim().is_empty() {
        m.push_str(&format!("\n## Pedido do dev\n\n{}\n", instrucao.trim()));
    }
    m
}

/// Roda a análise com a ferramenta e o modelo escolhidos para o agente.
pub fn executar(
    projeto: &Path,
    dir_app: &Path,
    analise: Analise,
    instrucao: &str,
    ao_iniciar: impl FnOnce(u32),
    deve_parar: impl Fn() -> bool,
    mut ao_progresso: impl FnMut(String),
) -> Resultado<VisaoAnalises> {
    if !armazem::pasta_memoria(projeto).is_dir() {
        return Err(regra!("Prepare o projeto antes."));
    }
    if crate::workspace::eh_workspace(projeto) {
        return Err(regra!("O workspace não tem código para analisar: abra um dos projetos dele."));
    }
    let config = armazem::ler_config(projeto);
    let papel = analise.papel();
    let perfil = equipe::perfil(papel);
    let ajustes = equipe::config_de(papel, &config);
    let sistema = crate::fluxo::montar_sistema(projeto, dir_app, papel, &config);
    let c = constituicao::analisar(&armazem::ler_ou_vazio(&armazem::arquivo_constituicao(projeto)));
    // Sem task: só as variáveis do comum.env (o harness roda testes que podem precisar delas).
    let (vars, _) = ambiente::analisar(&ambiente::ler_texto(projeto, None)?);
    let vscode = ajustes.ferramenta == Ferramenta::CopilotVscode;

    let pedido = Pedido {
        pasta: projeto.to_path_buf(),
        executavel: if ajustes.ferramenta == Ferramenta::CopilotCli { config.executavel_copilot.clone() } else { config.executavel_claude.clone() },
        modelo: ajustes.modelo.clone(),
        esforco: ajustes.esforco.clone(),
        sistema: sistema.texto,
        mensagem: mensagem(projeto, analise, instrucao),
        ferramentas: perfil.ferramentas.iter().map(|s| s.to_string()).collect(),
        negar: equipe::PROIBIDOS.iter().map(|s| s.to_string()).chain(constituicao::regras_de_bloqueio(&c)).collect(),
        edita: false,
        schema: serde_json::to_string(&serde_json::from_str::<Value>(perfil.schema)?)?,
        ambiente: if perfil.recebe_ambiente && !vscode { vars.iter().map(|v| (v.nome.clone(), v.valor.clone())).collect() } else { Vec::new() },
        diretorios_extras: Vec::new(),
        mcp: None,
        permitir_extra: Vec::new(),
    };
    let arquivo_resposta = armazem::pasta_memoria(projeto).join(format!(".resposta-{}.json", analise.id()));
    let mascara = vars.clone();
    let saida = ferramentas::executar(ajustes.ferramenta, pedido, &arquivo_resposta, ao_iniciar, deve_parar, move |l| ao_progresso(ambiente::mascarar(&l, &mascara)))?;
    let mut valor = match (saida.estruturado, saida.ok) {
        (Some(v), true) => v,
        _ => return Err(regra!("O {} não entregou a resposta: {}", perfil.nome, if saida.erro.is_empty() { "fora do formato pedido" } else { &saida.erro })),
    };
    ambiente::mascarar_json(&mut valor, &vars);
    let registro = Registro {
        em: agora(),
        ferramenta: ajustes.ferramenta,
        modelo: ajustes.modelo,
        custo_usd: saida.custo_usd,
        tokens: saida.tokens_entrada + saida.tokens_saida,
        duracao_ms: saida.duracao_ms,
    };

    match analise {
        Analise::Harness => {
            let proposta: PropostaHarness = serde_json::from_value(valor).map_err(|e| regra!("A resposta do Engenheiro de harness veio fora do formato: {e}"))?;
            let salvo = HarnessSalvo { proposta, registro, ..Default::default() };
            armazem::gravar(&arquivo_harness(projeto), &serde_json::to_string_pretty(&salvo)?)?;
        }
        Analise::RegrasDeNegocio => {
            let r: RelatorioDeNegocio = serde_json::from_value(valor).map_err(|e| regra!("A resposta do Analista de negócio veio fora do formato: {e}"))?;
            armazem::gravar(&arquivo_regras_json(projeto), &serde_json::to_string_pretty(&r)?)?;
            let nome = projeto.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let rodape = format!("Gerado pelo Crivo em {} · {:?} · {} · a fonte está em .memoria/regras-de-negocio.json", registro.em.get(..16).unwrap_or(&registro.em).replace('T', " "), registro.ferramenta, registro.modelo);
            armazem::gravar(&arquivo_regras_html(projeto), &relatorio::html(&r, &nome, &rodape))?;
        }
    }
    Ok(ler(projeto))
}

// ---------------------------------------------------------------------------
// Aplicar o harness
// ---------------------------------------------------------------------------

/// O `.claude/settings.json` do projeto. Sem arquivo, `{}`; com um erro, para: ele é
/// seu, e gravar por cima apagaria o que há nele.
fn ler_permissoes(caminho: &Path) -> Resultado<Value> {
    let bytes = match std::fs::read(caminho) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(json!({})),
        Err(e) => return Err(e.into()),
    };
    let texto = String::from_utf8_lossy(&bytes);
    let texto = texto.trim_start_matches('\u{feff}').trim();
    if texto.is_empty() {
        return Ok(json!({}));
    }
    serde_json::from_str(texto).map_err(|e| regra!("O .claude/settings.json tem um erro e não foi mudado ({e}). Conserte o arquivo e aplique de novo, ou desmarque as permissões."))
}

/// Aplica as partes escolhidas da última proposta. Devolve o que mudou.
pub fn aplicar_harness(projeto: &Path, partes: &PartesHarness) -> Resultado<Vec<String>> {
    let mut salvo: HarnessSalvo = serde_json::from_str(&armazem::ler_ou_vazio(&arquivo_harness(projeto))).map_err(|_| regra!("Não há proposta de harness. Gere uma primeiro."))?;
    let p = &salvo.proposta;
    let mut mudou = Vec::new();
    // Antes de mudar qualquer arquivo: um settings.json que não dá para ler não é trocado por um novo.
    let com_permissoes = partes.permissoes && !(p.permissoes.permitir.is_empty() && p.permissoes.negar.is_empty());
    let arquivo_permissoes = projeto.join(".claude").join("settings.json");
    let permissoes_atuais = if com_permissoes { ler_permissoes(&arquivo_permissoes)? } else { json!({}) };

    if partes.claude_md && !p.claude_md.trim().is_empty() {
        armazem::gravar(&projeto.join("CLAUDE.md"), &format!("{}\n", p.claude_md.trim_end()))?;
        mudou.push("CLAUDE.md".to_string());
    }
    if com_permissoes {
        armazem::gravar(&arquivo_permissoes, &serde_json::to_string_pretty(&mesclar_permissoes(permissoes_atuais, &p.permissoes))?)?;
        mudou.push(".claude/settings.json".to_string());
    }
    if partes.comando_teste && !p.comandos.testar.trim().is_empty() {
        let mut config = armazem::ler_config(projeto);
        config.comando_teste = p.comandos.testar.trim().to_string();
        armazem::gravar_config(projeto, &config)?;
        mudou.push(".memoria/projeto.json (comando de teste)".to_string());
    }
    if partes.protegidos && !p.protegidos.is_empty() {
        let caminho = armazem::arquivo_constituicao(projeto);
        let texto = if caminho.exists() { armazem::ler_ou_vazio(&caminho) } else { MODELO_CONSTITUICAO.to_string() };
        armazem::gravar(&caminho, &acrescentar_protegidos(&texto, &p.protegidos))?;
        mudou.push(".memoria/constituicao.md (arquivos protegidos)".to_string());
    }
    if mudou.is_empty() {
        return Err(regra!("Escolha ao menos uma parte para aplicar."));
    }
    salvo.aplicado_em = agora();
    salvo.aplicado = mudou.clone();
    armazem::gravar(&arquivo_harness(projeto), &serde_json::to_string_pretty(&salvo)?)?;
    Ok(mudou)
}

/// Junta as permissões propostas às que já existem no settings.json (sem repetir).
pub fn mesclar_permissoes(mut atual: Value, novas: &Permissoes) -> Value {
    if !atual.is_object() {
        atual = json!({});
    }
    let permissoes = atual.as_object_mut().expect("é objeto").entry("permissions").or_insert_with(|| json!({}));
    if !permissoes.is_object() {
        *permissoes = json!({});
    }
    for (campo, lista) in [("allow", &novas.permitir), ("deny", &novas.negar)] {
        let alvo = permissoes.as_object_mut().expect("é objeto").entry(campo).or_insert_with(|| json!([]));
        if !alvo.is_array() {
            *alvo = json!([]);
        }
        let arr = alvo.as_array_mut().expect("é lista");
        for item in lista {
            if !arr.iter().any(|x| x.as_str() == Some(item.as_str())) {
                arr.push(Value::String(item.clone()));
            }
        }
    }
    atual
}

/// Acrescenta padrões em `## Arquivos protegidos` (sem repetir os que já há).
pub fn acrescentar_protegidos(constituicao_md: &str, novos: &[String]) -> String {
    let atuais = constituicao::analisar(constituicao_md).protegidos;
    let mut todos = atuais.clone();
    for n in novos {
        if !todos.contains(n) {
            todos.push(n.clone());
        }
    }
    let lista = todos.iter().map(|p| format!("- {p}")).collect::<Vec<_>>().join("\n");
    spec::substituir_secao(constituicao_md, "Arquivos protegidos", &lista)
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn permissoes_mesclam_sem_repetir_e_sem_apagar() {
        let atual = json!({"model": "x", "permissions": {"allow": ["Bash(npm test:*)"]}});
        let novas = Permissoes { permitir: vec!["Bash(npm test:*)".into(), "Bash(npm run lint:*)".into()], negar: vec!["Bash(npm publish:*)".into()] };
        let v = mesclar_permissoes(atual, &novas);
        assert_eq!(v["model"], "x", "o que já havia continua");
        assert_eq!(v["permissions"]["allow"].as_array().unwrap().len(), 2);
        assert_eq!(v["permissions"]["deny"][0], "Bash(npm publish:*)");
    }

    #[test]
    fn protegidos_entram_na_secao_sem_repetir() {
        let md = "# C\n\n## Artigos\n- A.\n\n## Arquivos protegidos\n- *.lock\n";
        let novo = acrescentar_protegidos(md, &["*.lock".into(), "migrations/**".into()]);
        let c = constituicao::analisar(&novo);
        assert_eq!(c.protegidos, vec!["*.lock", "migrations/**"]);
        assert_eq!(c.artigos, vec!["A."], "os artigos ficam");
    }

    #[test]
    fn aplicar_sem_proposta_explica() {
        let dir = std::env::temp_dir().join(format!("tfl-harness-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        crate::projeto::preparar(&dir, false).unwrap();
        assert!(aplicar_harness(&dir, &PartesHarness { claude_md: true, ..Default::default() }).unwrap_err().to_string().contains("Gere uma primeiro"));
        // Com uma proposta, aplica só o que foi escolhido.
        let salvo = HarnessSalvo {
            proposta: PropostaHarness { claude_md: "# CLAUDE.md\nnovo".into(), comandos: Comandos { testar: "npm test".into(), ..Default::default() }, ..Default::default() },
            ..Default::default()
        };
        armazem::gravar(&arquivo_harness(&dir), &serde_json::to_string(&salvo).unwrap()).unwrap();
        let mudou = aplicar_harness(&dir, &PartesHarness { comando_teste: true, ..Default::default() }).unwrap();
        assert_eq!(mudou, vec![".memoria/projeto.json (comando de teste)"]);
        assert_eq!(armazem::ler_config(&dir).comando_teste, "npm test");
        assert!(!dir.join("CLAUDE.md").exists(), "o CLAUDE.md não foi escolhido");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn aplicar_nao_apaga_um_settings_json_com_erro() {
        let dir = std::env::temp_dir().join(format!("tfl-settings-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join(".claude")).unwrap();
        crate::projeto::preparar(&dir, false).unwrap();
        let salvo = HarnessSalvo {
            proposta: PropostaHarness { claude_md: "# novo".into(), permissoes: Permissoes { permitir: vec!["Bash(npm test)".into()], ..Default::default() }, ..Default::default() },
            ..Default::default()
        };
        armazem::gravar(&arquivo_harness(&dir), &serde_json::to_string(&salvo).unwrap()).unwrap();
        let settings = dir.join(".claude").join("settings.json");
        let partes = PartesHarness { claude_md: true, permissoes: true, ..Default::default() };

        let meu = "{\n  // minhas regras\n  \"env\": {\"A\": \"1\"}\n}";
        std::fs::write(&settings, meu).unwrap();
        assert!(aplicar_harness(&dir, &partes).unwrap_err().to_string().contains("não foi mudado"));
        assert_eq!(std::fs::read_to_string(&settings).unwrap(), meu);
        assert!(!dir.join("CLAUDE.md").exists(), "para antes de mudar qualquer arquivo");

        std::fs::write(&settings, "{\"env\": {\"A\": \"1\"}}").unwrap();
        aplicar_harness(&dir, &partes).unwrap();
        let novo: Value = serde_json::from_str(&std::fs::read_to_string(&settings).unwrap()).unwrap();
        assert_eq!((novo["env"]["A"].as_str(), novo["permissions"]["allow"][0].as_str()), (Some("1"), Some("Bash(npm test)")));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Um projeto pequeno de verdade (Python, com testes) para os testes ponta a ponta.
    fn projeto_exemplo(nome: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("tfl-analise-{nome}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("tests")).unwrap();
        std::fs::write(
            dir.join("pedidos.py"),
            "LIMITE_ITENS = 20\n\nclass ErroPedido(Exception):\n    pass\n\n\ndef criar_pedido(cliente, itens, estoque):\n    if not cliente.get(\"ativo\"):\n        raise ErroPedido(\"cliente inativo\")\n    if not itens or len(itens) > LIMITE_ITENS:\n        raise ErroPedido(\"quantidade de itens inválida\")\n    total = 0\n    for item in itens:\n        if estoque.get(item[\"sku\"], 0) < item[\"qtd\"]:\n            raise ErroPedido(\"sem estoque\")\n        total += item[\"preco\"] * item[\"qtd\"]\n    for item in itens:\n        estoque[item[\"sku\"]] -= item[\"qtd\"]\n    desconto = 0.1 if total >= 500 else 0\n    return {\"cliente\": cliente[\"id\"], \"total\": round(total * (1 - desconto), 2)}\n",
        )
        .unwrap();
        std::fs::write(
            dir.join("tests").join("test_pedidos.py"),
            "import unittest\nfrom pedidos import criar_pedido, ErroPedido\n\nclass T(unittest.TestCase):\n    def test_desconto(self):\n        e = {\"a\": 10}\n        p = criar_pedido({\"id\": 1, \"ativo\": True}, [{\"sku\": \"a\", \"qtd\": 5, \"preco\": 100}], e)\n        self.assertEqual(p[\"total\"], 450)\n        self.assertEqual(e[\"a\"], 5)\n\n    def test_inativo(self):\n        with self.assertRaises(ErroPedido):\n            criar_pedido({\"id\": 1, \"ativo\": False}, [{\"sku\": \"a\", \"qtd\": 1, \"preco\": 1}], {\"a\": 1})\n",
        )
        .unwrap();
        std::fs::write(dir.join("tests").join("__init__.py"), "").unwrap();
        crate::projeto::preparar(&dir, false).unwrap();
        dir
    }

    fn com_haiku(dir: &Path, papel: Papel) {
        let mut config = armazem::ler_config(dir);
        config.equipe.insert(papel, crate::modelo::ConfigAgente { modelo: "haiku".into(), ..Default::default() });
        armazem::gravar_config(dir, &config).unwrap();
    }

    /// Chama o Claude de verdade (custa centavos com o haiku).
    /// `cargo test -- --ignored --nocapture regras_de_negocio_de_verdade`
    #[test]
    #[ignore]
    fn regras_de_negocio_de_verdade() {
        let dir = projeto_exemplo("regras");
        com_haiku(&dir, Papel::Analista);
        let v = executar(&dir, &dir, Analise::RegrasDeNegocio, "", |_| {}, || false, |l| println!("· {l}")).expect("o Analista deveria responder");
        let r = v.regras.expect("o resumo das regras");
        println!("{r:#?}");
        assert!(r.fluxos >= 1 && r.regras >= 1);
        let html = std::fs::read_to_string(arquivo_regras_html(&dir)).unwrap();
        assert!(html.contains("<ol class=\"flow\">"));
        // Guarda uma cópia para olhar no navegador.
        let copia = std::env::temp_dir().join("tfl-regras-exemplo.html");
        std::fs::write(&copia, &html).unwrap();
        println!("HTML: {}", copia.display());
        // As regras passam a ir para o prompt das etapas.
        assert!(!ler_relatorio(&dir).unwrap().regras_para_prompt(40).is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// `cargo test -- --ignored --nocapture harness_de_verdade`
    #[test]
    #[ignore]
    fn harness_de_verdade() {
        let dir = projeto_exemplo("harness");
        com_haiku(&dir, Papel::Harness);
        let v = executar(&dir, &dir, Analise::Harness, "", |_| {}, || false, |l| println!("· {l}")).expect("o Engenheiro de harness deveria responder");
        let h = v.harness.expect("a proposta");
        println!("{:#?}", h.proposta.baseline);
        println!("comandos: {:?}\nprotegidos: {:?}\npermitir: {:?}\n---\n{}", h.proposta.comandos, h.proposta.protegidos, h.proposta.permissoes.permitir, h.proposta.claude_md);
        println!("custo: US$ {:.4}", h.registro.custo_usd);
        assert!(!h.proposta.claude_md.trim().is_empty());
        assert!(!dir.join("CLAUDE.md").exists(), "a proposta não escreve nada sozinha");
        let mudou = aplicar_harness(&dir, &PartesHarness { claude_md: true, permissoes: true, comando_teste: true, protegidos: false }).unwrap();
        println!("aplicado: {mudou:?}");
        assert!(dir.join("CLAUDE.md").exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

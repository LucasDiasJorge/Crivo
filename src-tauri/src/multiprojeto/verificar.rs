//! Os testes de todos os projetos da task, como uma verificação só.

use super::{com_codigo, Membro};
use crate::andamento::Andamento;
use crate::erro::Resultado;
use crate::modelo::{agora, ChecagemDoProjeto, ParteDaVerificacao, Verificacao};
use crate::verificacao;

/// Do que passou, só o fim interessa: o resto só encheria o prompt da correção.
const SAIDA_DO_QUE_PASSOU: usize = 500;

/// Roda as checagens e o comando de teste de cada projeto (um depois do outro) e junta
/// numa verificação só: passa se todos passarem. Um que falha não segura os outros: a
/// correção vê tudo de uma vez. Se você parar, os que faltam não rodam, e o resultado
/// não vale.
pub fn verificar_todos(membros: &[Membro], ambiente: &[(String, String)], andamento: &dyn Andamento) -> Resultado<Verificacao> {
    // Num workspace, a config do principal é a soma das dos projetos: rodar é com eles.
    let provas: Vec<(&Membro, ChecagemDoProjeto)> = com_codigo(membros).into_iter().flat_map(|m| m.config.provas().into_iter().map(move |p| (m, p))).collect();
    if provas.len() <= 1 {
        let (pasta, comando) = provas.first().map(|(m, p)| (&m.pasta, p.comando.as_str())).unwrap_or((&membros[0].pasta, ""));
        return verificacao::rodar(pasta, comando, ambiente, andamento);
    }
    let varios_projetos = provas.iter().any(|(m, _)| m.casa != provas[0].0.casa);
    let mut juntos = Verificacao { ok: true, em: agora(), ..Default::default() };
    let mut comandos = Vec::new();
    for (m, prova) in &provas {
        if andamento.parou() {
            break;
        }
        // O nome dos testes já é o do projeto, quando cada um só tem isso.
        let nome = match (varios_projetos, m.config.checagens.is_empty()) {
            (true, true) => m.nome.clone(),
            (true, false) => format!("{} · {}", m.nome, prova.nome),
            (false, _) => prova.nome.clone(),
        };
        let v = verificacao::rodar(&m.pasta, &prova.comando, ambiente, andamento)?;
        comandos.push(format!("{nome}: {}", v.comando));
        juntos.ok &= v.ok;
        if !v.ok && juntos.codigo_saida.is_none() {
            juntos.codigo_saida = v.codigo_saida;
        }
        juntos.duracao_ms += v.duracao_ms;
        let saida = if v.ok { verificacao::final_do_texto(&v.saida, SAIDA_DO_QUE_PASSOU) } else { v.saida };
        juntos.saida.push_str(&format!("===== {nome} ({}): {} =====\n{saida}\n\n", v.comando, if v.ok { "passou" } else { "falhou" }));
        juntos.partes.push(ParteDaVerificacao { nome, comando: v.comando, ok: v.ok, codigo_saida: v.codigo_saida, duracao_ms: v.duracao_ms });
    }
    juntos.comando = comandos.join(" · ");
    juntos.em = agora();
    Ok(juntos)
}

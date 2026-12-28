//! Os casos de uso do app: cada função pública aqui é uma ação do dev.
//!
//! Esta camada junta as peças (armazém, spec, gates, prompts, saídas) e não conhece o
//! Tauri nem a rede: recebe caminhos e valores simples, devolve dados. Por isso dá para
//! testar e reusar sem a janela. Quem a chama é a tabela de comandos (`comandos/`).
//!
//! | Arquivo | As ações de… |
//! |---|---|
//! | `tasks` | criar, escrever a spec, tipo, tags, projetos, excluir |
//! | `dividir` | repartir uma task grande em várias |
//! | `etapas` | avançar, voltar, reiniciar e o piloto automático |
//! | `agente` | rodar um agente de IA e aplicar a resposta |
//! | `codigo` | branch, cópia do código, testes do projeto, desfazer |
//! | `criterios` | a tabela do QA: marcas, ajustes, rejects e evidências |
//! | `scripts` | rodar de novo os scripts do QA e os pedidos por você |
//! | `decisoes` | propostas, achados, perguntas, pendências e intervenções |
//! | `progresso` | põe a task em dia com o código que a branch já tem |
//! | `memoria` | o que a task ensinou, gravado no fim |
//! | `configuracao` | Constituição, ambiente, equipe e prompt do projeto |
//! | `visao` | o que a tela mostra de uma task, com o gate avaliado |
//!
//! Padrão de quase toda função: **ler → validar → mudar → gravar → devolver a visão**.

mod agente;
mod codigo;
mod configuracao;
mod criterios;
mod decisoes;
mod dividir;
mod etapas;
mod memoria;
mod progresso;
mod scripts;
mod tasks;
mod visao;

#[cfg(test)]
pub(crate) mod apoio;
#[cfg(test)]
mod de_verdade;

use std::path::Path;

use crate::armazem;
use crate::erro::Resultado;
use crate::modelo::Task;

pub use agente::*;
pub use codigo::*;
pub use configuracao::*;
pub use criterios::*;
pub use decisoes::*;
pub use dividir::*;
pub use etapas::*;
pub use memoria::*;
pub use scripts::*;
pub use tasks::*;
pub use visao::*;

/// O fim de quase toda ação: grava a task e devolve o que a tela mostra.
fn gravar(projeto: &Path, task: Task) -> Resultado<VisaoTask> {
    armazem::gravar_task(projeto, &task)?;
    visao(projeto, task)
}

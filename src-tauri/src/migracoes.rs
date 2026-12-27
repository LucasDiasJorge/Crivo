//! Migrações que perdem dados: `DROP TABLE`, `DELETE` sem `WHERE` e os parecidos dos
//! frameworks. É texto e regra, sem IA: o gate mostra o que achou, e quem decide é você.
//!
//! O caminho de volta (`down`, `rollback`) não conta: desfazer uma tabela nova é
//! apagá-la, e isso é o normal.

/// Extensões de código em que um framework escreve migrações.
const CODIGO: &[&str] = &["py", "rb", "ts", "js", "mjs", "cjs", "php", "cs", "kt", "java", "go"];
const PASTAS: &[&str] = &["migration", "migrations", "migrate", "migracoes", "migracao"];

/// O começo do caminho de volta, em cada ferramenta.
const VOLTA: &[&str] = &[
    "def downgrade", "def down", "function down", "exports.down", "async down(", "down(queryrunner", "down(migrationbuilder", "void down(", "fun down(", "-- +goose down", "-- +migrate down", "-- migrate:down", "--rollback",
];
const IDA: &[&str] = &["def upgrade", "def up", "function up", "exports.up", "async up(", "void up(", "fun up(", "-- +goose up", "-- +migrate up", "-- migrate:up"];

/// O que os frameworks chamam para apagar (minúsculas), e como aparece no aviso.
const CHAMADAS: &[(&str, &str)] = &[
    ("op.drop_table(", "drop_table"),
    ("op.drop_column(", "drop_column"),
    ("drop_table ", "drop_table"),
    ("drop_table(", "drop_table"),
    ("remove_column ", "remove_column"),
    ("remove_column(", "remove_column"),
    (".droptable(", "dropTable"),
    (".droptableifexists(", "dropTableIfExists"),
    (".dropcolumn(", "dropColumn"),
    (".dropcolumns(", "dropColumns"),
    ("schema::drop", "Schema::drop"),
    ("migrations.deletemodel(", "DeleteModel"),
    ("migrations.removefield(", "RemoveField"),
];

fn partes(caminho: &str) -> (Vec<String>, String) {
    let c = caminho.replace('\\', "/").to_lowercase();
    let pastas: Vec<String> = c.split('/').map(str::to_string).collect();
    let extensao = c.rsplit_once('.').map(|(_, e)| e.to_string()).unwrap_or_default();
    (pastas, extensao)
}

/// O arquivo pode ser uma migração? (Pelo caminho: ler tudo o que mudou custaria mais.)
pub fn eh_migracao(caminho: &str) -> bool {
    let (pastas, extensao) = partes(caminho);
    let nome = pastas.last().cloned().unwrap_or_default();
    // Só desfaz: `001.down.sql`, `U1__x.sql` (Flyway), a pasta `rollback/`.
    let so_volta = nome.ends_with(".down.sql") || nome.ends_with("_down.sql") || nome.contains("rollback") || (nome.starts_with('u') && nome.contains("__")) || pastas.iter().any(|p| p == "rollback" || p == "rollbacks");
    if so_volta {
        return false;
    }
    let na_pasta = pastas[..pastas.len().saturating_sub(1)].iter().any(|p| PASTAS.contains(&p.as_str())) || pastas.iter().any(|p| p == "alembic");
    extensao == "sql" || (na_pasta && CODIGO.contains(&extensao.as_str()))
}

/// O que há de destrutivo no texto (o arquivo inteiro, se é novo, ou só as linhas que
/// entraram). Cada item já diz o quê: `DROP TABLE clientes`.
pub fn destrutivas(caminho: &str, texto: &str) -> Vec<String> {
    let ida = sem_a_volta(texto);
    let mut achados = if partes(caminho).1 == "sql" { no_sql(&ida) } else { no_codigo(&ida) };
    achados.dedup();
    let mut vistos = std::collections::HashSet::new();
    achados.retain(|a| vistos.insert(a.clone()));
    achados
}

fn sem_a_volta(texto: &str) -> String {
    let mut na_volta = false;
    texto
        .lines()
        .filter(|l| {
            let l = l.trim().to_lowercase();
            if VOLTA.iter().any(|v| l.contains(v)) {
                na_volta = true;
            } else if IDA.iter().any(|v| l.contains(v)) {
                na_volta = false;
            }
            !na_volta
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn no_codigo(texto: &str) -> Vec<String> {
    let mut achados = Vec::new();
    let mut sql = String::new();
    for linha in texto.lines() {
        let l = linha.trim();
        if ["#", "//", "*"].iter().any(|c| l.starts_with(c)) {
            continue;
        }
        let minuscula = l.to_lowercase();
        if let Some((_, nome)) = CHAMADAS.iter().find(|(c, _)| minuscula.contains(c)) {
            let alvo: Vec<&str> = entre_aspas(l).into_iter().take(2).collect();
            achados.push(if alvo.is_empty() { nome.to_string() } else { format!("{nome} {}", alvo.join(".")) });
            continue;
        }
        sql.push_str(l);
        sql.push('\n');
    }
    // SQL escrito dentro do código (`op.execute("DROP TABLE x")`): cada texto entre
    // aspas é um comando. As crases e as aspas triplas podem ter várias linhas.
    achados.extend(textos_do_codigo(&sql).iter().flat_map(|t| no_sql(t)));
    achados
}

/// Os nomes entre aspas de uma linha: `'clientes', 'email'` (e os símbolos do Ruby).
fn entre_aspas(linha: &str) -> Vec<&str> {
    let mut achados = Vec::new();
    let mut resto = linha;
    while let Some(i) = resto.find(['\'', '"', ':']) {
        let marca = resto.as_bytes()[i] as char;
        resto = &resto[i + 1..];
        let nome = match marca {
            ':' => resto.split(|c: char| !(c.is_alphanumeric() || c == '_')).next(),
            _ => resto.split_once(marca).map(|(dentro, _)| dentro),
        };
        if let Some(nome) = nome.filter(|n| !n.is_empty()) {
            achados.push(nome);
            resto = &resto[nome.len()..];
            resto = resto.strip_prefix(marca).unwrap_or(resto);
        }
    }
    achados
}

fn textos_do_codigo(codigo: &str) -> Vec<String> {
    let mut achados = Vec::new();
    let mut resto = codigo;
    while let Some(i) = resto.find(['\'', '"', '`']) {
        let marca = &resto[i..i + 1];
        let tripla = marca.repeat(3);
        let fecha = if resto[i..].starts_with(&tripla) { tripla.as_str() } else { marca };
        let dentro = &resto[i + fecha.len()..];
        let Some(fim) = dentro.find(fecha) else { break };
        achados.push(dentro[..fim].to_string());
        resto = &dentro[fim + fecha.len()..];
    }
    achados
}

fn no_sql(texto: &str) -> Vec<String> {
    sem_comentarios(texto).split(';').filter_map(um_comando).collect()
}

fn sem_comentarios(sql: &str) -> String {
    let mut limpo = String::with_capacity(sql.len());
    let mut resto = sql;
    while let Some(i) = resto.find("/*") {
        limpo.push_str(&resto[..i]);
        resto = resto[i..].find("*/").map(|f| &resto[i + f + 2..]).unwrap_or("");
    }
    limpo.push_str(resto);
    limpo.lines().map(|l| l.split("--").next().unwrap_or("")).collect::<Vec<_>>().join("\n")
}

fn um_comando(sql: &str) -> Option<String> {
    let palavras: Vec<&str> = sql.split_whitespace().collect();
    let maiusculas: Vec<String> = palavras.iter().map(|p| p.to_uppercase()).collect();
    let m: Vec<&str> = maiusculas.iter().map(String::as_str).collect();
    // O nome depois de `IF EXISTS`, `ONLY`…, sem aspas nem vírgula.
    let nome = |de: usize| {
        let i = (de..m.len()).find(|i| !matches!(m[*i], "IF" | "EXISTS" | "ONLY" | "TABLE"))?;
        Some(palavras[i].trim_matches(|c: char| matches!(c, '"' | '`' | '[' | ']' | ',' | '(' | ')')).to_string())
    };
    let com_nome = |verbo: &str, de: usize| Some(format!("{verbo} {}", nome(de).unwrap_or_default()).trim().to_string());
    let tem = |p: &str| m.iter().any(|x| x.trim_end_matches(',') == p || x.starts_with(&format!("{p}(")));
    match m.as_slice() {
        ["DROP", que @ ("TABLE" | "DATABASE" | "SCHEMA"), ..] => com_nome(&format!("DROP {que}"), 2),
        ["TRUNCATE", ..] => com_nome("TRUNCATE", 1),
        ["DELETE", "FROM", ..] if !tem("WHERE") => com_nome("DELETE sem WHERE em", 2),
        ["UPDATE", ..] if tem("SET") && !tem("WHERE") => com_nome("UPDATE sem WHERE em", 1),
        ["ALTER", "TABLE", ..] => {
            let tabela = nome(2)?;
            let i = (3..m.len()).find(|i| m[*i] == "DROP" && !matches!(m.get(i + 1), Some(&("CONSTRAINT" | "INDEX" | "KEY" | "FOREIGN" | "PRIMARY" | "DEFAULT" | "NOT" | "CHECK" | "EXPRESSION" | "IDENTITY"))));
            // `ALTER COLUMN x DROP DEFAULT` não perde nada.
            i.map(|i| {
                let de = if m.get(i + 1) == Some(&"COLUMN") { i + 2 } else { i + 1 };
                format!("DROP COLUMN {tabela}.{}", nome(de).unwrap_or_default())
            })
        }
        _ => None,
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn sql(t: &str) -> Vec<String> {
        destrutivas("db/001.sql", t)
    }

    #[test]
    fn acha_o_que_perde_dados() {
        assert_eq!(sql("DROP TABLE IF EXISTS clientes;"), ["DROP TABLE clientes"]);
        assert_eq!(sql("alter table pedidos\n  drop column total;"), ["DROP COLUMN pedidos.total"]);
        assert_eq!(sql("ALTER TABLE pedidos DROP total"), ["DROP COLUMN pedidos.total"]);
        assert_eq!(sql("DELETE FROM logs;"), ["DELETE sem WHERE em logs"]);
        assert_eq!(sql("UPDATE contas SET ativo = false;"), ["UPDATE sem WHERE em contas"]);
        assert_eq!(sql("TRUNCATE TABLE logs;"), ["TRUNCATE logs"]);
    }

    #[test]
    fn nao_acusa_o_que_e_seguro() {
        for ok in [
            "CREATE TABLE a (id int);",
            "DELETE FROM logs WHERE id = 1;",
            "UPDATE contas SET ativo = false\nWHERE id = 2;",
            "ALTER TABLE a DROP CONSTRAINT fk;",
            "ALTER TABLE a ALTER COLUMN b DROP NOT NULL;",
            "DROP INDEX idx;",
            "-- DROP TABLE a;\n/* DELETE FROM b; */ SELECT 1;",
            "-- +goose Up\nCREATE TABLE a (id int);\n-- +goose Down\nDROP TABLE a;",
        ] {
            assert!(sql(ok).is_empty(), "{ok}: {:?}", sql(ok));
        }
    }

    #[test]
    fn frameworks_so_contam_na_ida() {
        let alembic = "def upgrade():\n    op.drop_column('clientes', 'email')\n    op.execute(\"DELETE FROM logs\")\n\ndef downgrade():\n    op.drop_table('x')\n";
        assert_eq!(destrutivas("alembic/versions/1.py", alembic), ["drop_column clientes.email", "DELETE sem WHERE em logs"]);
        let knex = "exports.up = k => k.schema.createTable('a', t => {});\nexports.down = k => k.schema.dropTable('a');";
        assert!(destrutivas("migrations/1.js", knex).is_empty());
        assert_eq!(destrutivas("db/migrate/1.rb", "def change\n  remove_column :users, :email\nend"), ["remove_column users.email"]);
    }

    #[test]
    fn sabe_o_que_e_migracao() {
        for sim in ["db/001.sql", "src/migrations/2024_x.ts", "alembic/versions/1.py", "db/migrate/1.rb"] {
            assert!(eh_migracao(sim), "{sim}");
        }
        for nao in ["src/a.ts", "migrations/README.md", "db/001.down.sql", "db/U1__x.sql", "db/rollback/1.sql"] {
            assert!(!eh_migracao(nao), "{nao}");
        }
    }
}

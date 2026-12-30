use chess_review_core::store::Store;
use rusqlite::Connection;
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq)]
struct DocCol {
    name: String,
    col_type: String,
    nullable: bool,
}

fn schema_doc_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/esquema-sqlite.md")
}

fn local_docs_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/banco-de-dados.md")
}

fn parse_doc_tables(md: &str) -> BTreeMap<String, Vec<DocCol>> {
    let mut tables: BTreeMap<String, Vec<DocCol>> = BTreeMap::new();
    let mut current: Option<String> = None;
    let mut in_table = false;

    for line in md.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("### `") {
            if let Some(name) = rest.strip_suffix('`') {
                current = Some(name.to_string());
                tables.entry(name.to_string()).or_default();
                in_table = false;
                continue;
            }
        }
        if trimmed.starts_with("## ") {
            current = None;
            in_table = false;
            continue;
        }
        if current.is_some() && trimmed.starts_with("| Coluna |") {
            in_table = true;
            continue;
        }
        if in_table && trimmed.starts_with("|---") {
            continue;
        }
        if in_table {
            if !trimmed.starts_with('|') {
                in_table = false;
                continue;
            }
            let parts: Vec<&str> = trimmed.split('|').map(|s| s.trim()).collect();
            // "| `col` | `type` | não | desc |" -> ["", "`col`", "`type`", "não", "desc", ""]
            if parts.len() >= 5 {
                let col_name = parts[1].trim_matches('`').to_string();
                let col_type = parts[2].trim_matches('`').to_ascii_lowercase();
                let nullable = match parts[3] {
                    "sim" => true,
                    "não" => false,
                    other => panic!("valor inesperado na coluna Nulo: {other}"),
                };
                if let Some(tbl) = &current {
                    tables.get_mut(tbl).unwrap().push(DocCol {
                        name: col_name,
                        col_type,
                        nullable,
                    });
                }
            }
        }
    }
    tables
}

fn parse_mermaid(md: &str) -> (BTreeSet<String>, BTreeSet<(String, String)>) {
    let mut tables = BTreeSet::new();
    let mut fks = BTreeSet::new();
    let mut in_mermaid = false;
    let mut in_block_body = false;

    for line in md.lines() {
        let t = line.trim();
        if t == "```mermaid" {
            in_mermaid = true;
            continue;
        }
        if in_mermaid && t == "```" {
            break;
        }
        if !in_mermaid || t == "erDiagram" || t.is_empty() {
            continue;
        }
        if in_block_body {
            if t == "}" {
                in_block_body = false;
            }
            continue;
        }
        if t.ends_with('{') {
            let name = t.trim_end_matches('{').trim();
            if !name.is_empty() {
                tables.insert(name.to_string());
            }
            in_block_body = true;
            continue;
        }
        // Relação: `games ||--o| analyses : possui`
        if let Some((lhs, rhs)) = t.split_once("--") {
            let parent = lhs.split_whitespace().next().unwrap().to_string();
            let child = rhs
                .split_whitespace()
                .nth(1)
                .unwrap_or_else(|| panic!("relação inválida no mermaid: {t}"))
                .to_string();
            tables.insert(parent.clone());
            tables.insert(child.clone());
            fks.insert((child, parent));
        }
    }
    (tables, fks)
}

type TableMap = BTreeMap<String, Vec<DocCol>>;
type FkSet = BTreeSet<(String, String)>;

fn read_db_schema(conn: &Connection) -> (TableMap, FkSet) {
    let mut stmt = conn
        .prepare(
            "SELECT name FROM sqlite_master
              WHERE type = 'table' AND name NOT LIKE 'sqlite_%'
              ORDER BY name",
        )
        .unwrap();
    let table_names: Vec<String> = stmt
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();

    let mut tables = BTreeMap::new();
    let mut fks = BTreeSet::new();

    for table in table_names {
        let mut info = conn
            .prepare(&format!("PRAGMA table_info(\"{table}\")"))
            .unwrap();
        let cols: Vec<DocCol> = info
            .query_map([], |r| {
                let name: String = r.get(1)?;
                let col_type: String = r.get::<_, String>(2)?.to_ascii_lowercase();
                let notnull: i64 = r.get(3)?;
                let pk: i64 = r.get(5)?;
                // Em SQLite, apenas INTEGER PRIMARY KEY é implicitamente NOT NULL mesmo com notnull=0.
                let nullable = notnull == 0 && !(pk > 0 && col_type == "integer");
                Ok(DocCol {
                    name,
                    col_type,
                    nullable,
                })
            })
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        tables.insert(table.clone(), cols);

        let mut fk_stmt = conn
            .prepare(&format!("PRAGMA foreign_key_list(\"{table}\")"))
            .unwrap();
        let fk_rows: Vec<String> = fk_stmt
            .query_map([], |r| r.get(2))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        for parent in fk_rows {
            fks.insert((table.clone(), parent));
        }
    }

    (tables, fks)
}

#[test]
fn banco_de_dados_doc_matches_migrated_sqlite() {
    let dir = tempfile::tempdir().unwrap();
    let db_path = dir.path().join("check.db");
    drop(Store::open(&db_path).unwrap());

    let conn = Connection::open(&db_path).unwrap();
    let (db_tables, db_fks) = read_db_schema(&conn);

    assert_doc_matches(&schema_doc_path(), &db_tables, &db_fks);

    let local_doc = local_docs_path();
    if local_doc.exists() {
        assert_doc_matches(&local_doc, &db_tables, &db_fks);
    }
}

fn assert_doc_matches(path: &PathBuf, db_tables: &TableMap, db_fks: &FkSet) {
    let md = std::fs::read_to_string(path)
        .unwrap_or_else(|e| panic!("falha ao ler {}: {e}", path.display()));
    let doc_tables = parse_doc_tables(&md);
    let (mermaid_tables, mermaid_fks) = parse_mermaid(&md);

    let db_names: BTreeSet<String> = db_tables.keys().cloned().collect();
    let doc_names: BTreeSet<String> = doc_tables.keys().cloned().collect();
    assert_eq!(
        db_names,
        doc_names,
        "tabelas do banco vs {}",
        path.display()
    );
    assert_eq!(
        db_names,
        mermaid_tables,
        "tabelas do banco vs diagrama mermaid em {}",
        path.display()
    );

    for (name, db_cols) in db_tables {
        let doc_cols = &doc_tables[name];
        assert_eq!(
            db_cols,
            doc_cols,
            "colunas da tabela `{name}` divergem entre banco e {}",
            path.display()
        );
    }

    assert_eq!(
        db_fks,
        &mermaid_fks,
        "chaves estrangeiras do banco vs diagrama mermaid em {}",
        path.display()
    );
}

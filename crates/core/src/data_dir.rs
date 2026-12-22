//! Localização do banco local e migração do diretório de dados de versões antigas do app.

use crate::store::Store;
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Nome do arquivo do banco dentro do diretório de dados do app.
pub const DB_FILE: &str = "chess-review.db";

/// Marca, no diretório novo, que a busca pelo banco antigo falhou e precisa ser refeita.
const PENDING_FILE: &str = "migracao-pendente";

/// Cópia temporária do banco antigo, usada só durante a junção.
const MERGE_FILE: &str = "chess-review.anterior.db";

/// Arquivos auxiliares do SQLite: sem eles, um banco fechado à força perderia dados.
const SIDE_SUFFIXES: [&str; 3] = ["-wal", "-shm", "-journal"];

/// Se `new_dir` ainda não tem banco, copia para ele o de uma versão antiga do app.
///
/// Versões antigas usavam outro identificador, e portanto um diretório irmão de `new_dir` com nome
/// `com.<algo>.chessreview`. Havendo mais de um, vale o banco modificado por último. O original nunca
/// é alterado, e o nome final só aparece em `new_dir` depois da cópia completa.
///
/// Se `new_dir` já tem banco, nada acontece, exceto quando uma abertura anterior deixou a migração
/// pendente (veja [`prepare_db`]): o banco antigo é então juntado ao novo, sem substituir nada dele.
///
/// Devolve o caminho do banco migrado, ou `None` quando não havia o que migrar.
pub fn migrate_legacy_db(new_dir: &Path) -> io::Result<Option<PathBuf>> {
    let target = new_dir.join(DB_FILE);
    let pending = new_dir.join(PENDING_FILE);
    let has_db = target.try_exists()?;
    if has_db && !pending.try_exists()? {
        return Ok(None);
    }
    let legacy = find_legacy_db(new_dir)?;
    if let Some(legacy) = &legacy {
        if has_db {
            merge_db(legacy, new_dir)?;
        } else {
            copy_db(legacy, &target)?;
        }
    }
    remove_if_exists(&pending)?;
    Ok(legacy)
}

fn find_legacy_db(new_dir: &Path) -> io::Result<Option<PathBuf>> {
    let Some(parent) = new_dir.parent() else {
        return Ok(None);
    };
    let mut newest: Option<(SystemTime, PathBuf)> = None;
    for entry in fs::read_dir(parent)? {
        let entry = entry?;
        if !entry.file_name().to_str().is_some_and(is_legacy_name) {
            continue;
        }
        let db = entry.path().join(DB_FILE);
        // Só a ausência do banco descarta a pasta. Qualquer outro erro (permissão, disco) é propagado:
        // confundi-lo com "não existe" faria o app desistir dos dados antigos.
        let modified = match File::open(&db) {
            Ok(file) => file.metadata()?.modified()?,
            Err(e) if is_absent(&e) => continue,
            Err(e) => return Err(e),
        };
        if newest.as_ref().is_none_or(|(best, _)| modified > *best) {
            newest = Some((modified, db));
        }
    }
    Ok(newest.map(|(_, db)| db))
}

fn is_absent(e: &io::Error) -> bool {
    matches!(
        e.kind(),
        io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
    )
}

fn is_legacy_name(name: &str) -> bool {
    name.strip_prefix("com.")
        .and_then(|rest| rest.strip_suffix(".chessreview"))
        .is_some_and(|middle| !middle.is_empty() && !middle.contains('.'))
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    name.into()
}

/// Junta o banco antigo ao novo. Trabalha sobre uma cópia, para não alterar o original.
fn merge_db(legacy: &Path, new_dir: &Path) -> io::Result<()> {
    let copy = new_dir.join(MERGE_FILE);
    copy_db(legacy, &copy)?;
    let merged = Store::open(&new_dir.join(DB_FILE))
        .and_then(|store| store.merge_from(&copy))
        .map_err(io::Error::other);
    remove_side_files(&copy)?;
    remove_if_exists(&copy)?;
    merged
}

fn copy_db(legacy: &Path, target: &Path) -> io::Result<()> {
    let result = remove_side_files(target).and_then(|()| try_copy_db(legacy, target));
    if result.is_err() {
        // O erro original é o que importa; a limpeza é o melhor esforço possível.
        let _ = remove_side_files(target);
        for suffix in SIDE_SUFFIXES.iter().chain(&[""]) {
            let _ = fs::remove_file(partial(&with_suffix(target, suffix)));
        }
    }
    result
}

/// Copia tudo com nomes provisórios e só então renomeia, com o banco por último.
fn try_copy_db(legacy: &Path, target: &Path) -> io::Result<()> {
    let mut copied = Vec::new();
    for suffix in SIDE_SUFFIXES {
        let side = with_suffix(legacy, suffix);
        if side.try_exists()? {
            copied.push((side, with_suffix(target, suffix)));
        }
    }
    copied.push((legacy.to_path_buf(), target.to_path_buf()));

    for (from, to) in &copied {
        let mut out = File::create(partial(to))?;
        io::copy(&mut File::open(from)?, &mut out)?;
        out.sync_all()?;
    }
    for (_, to) in &copied {
        fs::rename(partial(to), to)?;
    }
    Ok(())
}

/// Auxiliares sem o banco correspondente são restos de uma cópia interrompida.
fn remove_side_files(target: &Path) -> io::Result<()> {
    for suffix in SIDE_SUFFIXES {
        remove_if_exists(&with_suffix(target, suffix))?;
    }
    Ok(())
}

fn remove_if_exists(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

fn partial(path: &Path) -> PathBuf {
    with_suffix(path, ".parcial")
}

/// Banco que o app deve abrir nesta execução.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreparedDb {
    pub path: PathBuf,
    /// Falha na migração, que não impede o uso do app e deve ser registrada.
    pub warning: Option<String>,
}

/// Migra o banco antigo, se houver, e decide qual banco abrir. Nunca falha.
///
/// Uma falha nunca encerra a migração: ela é tentada de novo na próxima abertura. Até lá,
/// - se o banco antigo pode ser lido mas não copiado (disco cheio, por exemplo), o app o usa onde ele
///   está, e nenhum banco é criado em `new_dir`;
/// - se nem foi possível procurá-lo (pasta sem permissão, por exemplo), o app usa o banco novo e deixa
///   uma marca em `new_dir`. Quando o banco antigo voltar a ser acessível, suas partidas, análises e
///   configurações são juntadas às do novo, que prevalecem.
pub fn prepare_db(new_dir: &Path) -> PreparedDb {
    let new_db = new_dir.join(DB_FILE);
    let Err(error) = migrate_legacy_db(new_dir) else {
        return PreparedDb {
            path: new_db,
            warning: None,
        };
    };
    let mut warning =
        format!("não foi possível migrar o banco de dados da versão anterior: {error}");
    let has_new_db = new_db.try_exists().unwrap_or(true);
    let path = match find_legacy_db(new_dir) {
        Ok(Some(legacy)) if !has_new_db => legacy,
        _ => {
            if let Err(e) = File::create(new_dir.join(PENDING_FILE)) {
                warning += &format!("; a nova tentativa não pôde ser agendada: {e}");
            }
            new_db
        }
    };
    warning += &format!("; usando {}", path.display());
    PreparedDb {
        path,
        warning: Some(warning),
    }
}

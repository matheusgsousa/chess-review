//! Regras da atualização do app: versões, manifesto e quem pode se atualizar.
//! Puro: sem rede e sem Tauri.

use serde::Deserialize;
use std::collections::HashMap;

pub const REPO_URL: &str = "https://github.com/matheusgsousa/chess-review";

pub fn releases_url() -> String {
    format!("{REPO_URL}/releases")
}

pub fn manifest_url() -> String {
    format!("{REPO_URL}/releases/latest/download/latest.json")
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum UpdaterError {
    #[error("manifesto de atualização inválido: {0}")]
    InvalidManifest(String),
}

#[derive(Debug, Clone, Deserialize)]
pub struct PlatformAsset {
    pub signature: String,
    pub url: String,
}

/// O `latest.json` publicado como asset da Release.
#[derive(Debug, Clone, Deserialize)]
pub struct ReleaseManifest {
    pub version: String,
    pub notes: Option<String>,
    pub pub_date: Option<String>,
    pub platforms: HashMap<String, PlatformAsset>,
}

/// Lê `X.Y.Z`, com `v` opcional. Pré-releases e qualquer outro formato dão `None`.
fn parse_version(text: &str) -> Option<(u64, u64, u64)> {
    let mut parts = text.strip_prefix('v').unwrap_or(text).split('.').map(|p| {
        if p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        p.parse::<u64>().ok()
    });
    let version = (parts.next()??, parts.next()??, parts.next()??);
    parts.next().is_none().then_some(version)
}

/// `true` só se `remote` for maior que `current`. Entrada inválida ou
/// pré-release resulta em `false`.
pub fn is_newer_version(current: &str, remote: &str) -> bool {
    match (parse_version(current), parse_version(remote)) {
        (Some(current), Some(remote)) => remote > current,
        _ => false,
    }
}

/// Exige `version` no formato `X.Y.Z` e ao menos uma plataforma.
pub fn parse_manifest(json: &str) -> Result<ReleaseManifest, UpdaterError> {
    let manifest: ReleaseManifest =
        serde_json::from_str(json).map_err(|e| UpdaterError::InvalidManifest(e.to_string()))?;
    if parse_version(&manifest.version).is_none() {
        return Err(UpdaterError::InvalidManifest(format!(
            "versão \"{}\" fora do formato X.Y.Z",
            manifest.version
        )));
    }
    if manifest.platforms.is_empty() {
        return Err(UpdaterError::InvalidManifest(
            "nenhuma plataforma".to_string(),
        ));
    }
    Ok(manifest)
}

/// Tipo de pacote gravado no executável pelo bundler do Tauri.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PackageKind {
    Nsis,
    AppImage,
    /// Portátil, pacote Arch, `tauri dev` ou qualquer outro tipo.
    Unknown,
}

/// Se esta instalação pode trocar a si mesma. `appimage_env` diz se `APPIMAGE`
/// está definida: sem ela, o updater não sabe qual arquivo substituir.
/// Na dúvida, `false`: o app não executa instalador.
pub fn can_self_update(kind: PackageKind, appimage_env: bool) -> bool {
    match kind {
        PackageKind::Nsis => true,
        PackageKind::AppImage => appimage_env,
        PackageKind::Unknown => false,
    }
}

use chess_review_core::updater::{
    can_self_update, is_newer_version, manifest_url, parse_manifest, releases_url, PackageKind,
    UpdaterError,
};

#[test]
fn so_considera_nova_uma_versao_estavel_maior() {
    for (current, remote, expected) in [
        ("0.1.0", "0.2.0", true),
        ("0.2.0", "0.2.1", true),
        ("0.9.9", "1.0.0", true),
        ("0.2.9", "0.2.10", true),
        ("0.2.0", "v0.3.0", true),
        ("v0.2.0", "0.3.0", true),
        ("0.2.0", "0.2.0", false),
        ("0.2.0", "v0.2.0", false),
        ("0.2.0", "0.1.9", false),
        ("1.0.0", "0.9.9", false),
        ("0.2.0", "0.3.0-beta.1", false),
        ("0.2.0", "0.3", false),
        ("0.2.0", "0.3.0.1", false),
        ("0.2.0", "0.+3.0", false),
        ("0.2.0", "vv0.3.0", false),
        ("0.2.0", "", false),
        ("0.2.0", "abc", false),
        ("abc", "0.3.0", false),
    ] {
        assert_eq!(
            is_newer_version(current, remote),
            expected,
            "{current} -> {remote}"
        );
    }
}

#[test]
fn le_o_manifesto_publicado_na_release() {
    let manifest = parse_manifest(
        r#"{
          "version": "0.3.0",
          "notes": "Chess Review v0.3.0",
          "pub_date": "2026-01-02T03:04:05Z",
          "platforms": {
            "windows-x86_64": { "signature": "assinatura-win", "url": "https://example.com/app.exe" },
            "linux-x86_64": { "signature": "assinatura-linux", "url": "https://example.com/app.AppImage" }
          }
        }"#,
    )
    .unwrap();

    assert_eq!(manifest.version, "0.3.0");
    assert_eq!(manifest.notes.as_deref(), Some("Chess Review v0.3.0"));
    assert_eq!(manifest.pub_date.as_deref(), Some("2026-01-02T03:04:05Z"));
    assert_eq!(manifest.platforms.len(), 2);
    let windows = &manifest.platforms["windows-x86_64"];
    assert_eq!(windows.signature, "assinatura-win");
    assert_eq!(windows.url, "https://example.com/app.exe");
}

#[test]
fn notas_e_data_do_manifesto_sao_opcionais() {
    let manifest = parse_manifest(
        r#"{"version":"0.3.0","platforms":{"linux-x86_64":{"signature":"s","url":"u"}}}"#,
    )
    .unwrap();

    assert_eq!(manifest.notes, None);
    assert_eq!(manifest.pub_date, None);
}

#[test]
fn recusa_manifesto_invalido() {
    for json in [
        "",
        "<html>404</html>",
        r#"{"platforms":{"linux-x86_64":{"signature":"s","url":"u"}}}"#,
        r#"{"version":"0.3","platforms":{"linux-x86_64":{"signature":"s","url":"u"}}}"#,
        r#"{"version":"0.3.0-rc.1","platforms":{"linux-x86_64":{"signature":"s","url":"u"}}}"#,
        r#"{"version":"0.3.0","platforms":{}}"#,
        r#"{"version":"0.3.0"}"#,
        r#"{"version":"0.3.0","platforms":{"linux-x86_64":{"url":"u"}}}"#,
    ] {
        assert!(
            matches!(parse_manifest(json), Err(UpdaterError::InvalidManifest(_))),
            "deveria recusar: {json}"
        );
    }
}

#[test]
fn so_o_instalador_windows_e_o_appimage_montado_se_atualizam() {
    for (instalacao, kind, appimage_env, expected) in [
        ("Windows, instalador NSIS", PackageKind::Nsis, false, true),
        ("Windows, portátil", PackageKind::Unknown, false, false),
        ("Linux, AppImage", PackageKind::AppImage, true, true),
        (
            "Linux, AppImage extraído",
            PackageKind::AppImage,
            false,
            false,
        ),
        (
            "Linux, pacote Arch ou tauri dev",
            PackageKind::Unknown,
            false,
            false,
        ),
        (
            "tipo desconhecido com APPIMAGE herdada do ambiente",
            PackageKind::Unknown,
            true,
            false,
        ),
    ] {
        assert_eq!(
            can_self_update(kind, appimage_env),
            expected,
            "{instalacao}"
        );
    }
}

#[test]
fn urls_apontam_para_as_releases_do_repositorio() {
    assert_eq!(
        releases_url(),
        "https://github.com/matheusgsousa/chess-review/releases"
    );
    assert_eq!(
        manifest_url(),
        "https://github.com/matheusgsousa/chess-review/releases/latest/download/latest.json"
    );
}

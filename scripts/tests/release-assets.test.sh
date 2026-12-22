#!/usr/bin/env bash
# Testes de scripts/release-assets.sh, com arquivos falsos em diretório temporário.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
SCRIPT="$ROOT/scripts/release-assets.sh"
VERSION="$(jq -r .version "$ROOT/src-tauri/tauri.conf.json")"
TAG="v$VERSION"
REPO="dono/repo"
SETUP="Chess Review_${VERSION}_x64-setup.exe"
APPIMAGE="Chess Review_${VERSION}_amd64.AppImage"

# O ID aparece por extenso no comentário da pubkey: "... public key: <16 hex>".
APP_KEY_ID="$(jq -r .plugins.updater.pubkey "$ROOT/src-tauri/tauri.conf.json" |
  base64 -d | sed -n '1s/.*: //p')"
OTHER_KEY_ID="0123456789ABCDEF"

TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
FAILED=0
DIR=""

ok() { echo "ok - $1"; }
not_ok() {
  echo "FALHOU - $1" >&2
  FAILED=1
}

# Arquivo .sig no formato do Tauri: minisign em base64, com o ID em ordem inversa.
# A assinatura em si é falsa: o script confere só o ID da chave.
fake_sig() {
  local key_id="$1" label="$2" bytes="" i
  for ((i = 14; i >= 0; i -= 2)); do bytes+="\\x${key_id:i:2}"; done
  {
    echo "untrusted comment: $label"
    { printf 'ED%b' "$bytes" && head -c 64 /dev/zero; } | base64 -w0
    printf '\ntrusted comment: teste\n'
    head -c 64 /dev/zero | base64 -w0
    echo
  } | base64 -w0
}

# Diretório novo com os assets como saem dos jobs de build.
new_assets() {
  DIR="$(mktemp -d "$TMP/assets.XXXX")"
  echo "instalador" >"$DIR/$SETUP"
  fake_sig "$APP_KEY_ID" windows >"$DIR/$SETUP.sig"
  echo "appimage" >"$DIR/$APPIMAGE"
  fake_sig "$APP_KEY_ID" linux >"$DIR/$APPIMAGE.sig"
  echo "portatil" >"$DIR/chess-review-windows-x64-portable.zip"
}

expect_success() {
  local name="$1"
  shift
  if "$SCRIPT" "$@" >"$TMP/out" 2>&1; then
    ok "$name"
  else
    not_ok "$name: $(cat "$TMP/out")"
  fi
}

# Exige saída diferente de 0 e o motivo em stderr.
expect_failure() {
  local name="$1" reason="$2"
  shift 2
  if "$SCRIPT" "$@" >/dev/null 2>"$TMP/err"; then
    not_ok "$name: deveria falhar"
  elif grep -qF -- "$reason" "$TMP/err"; then
    ok "$name"
  else
    not_ok "$name: motivo inesperado: $(cat "$TMP/err")"
  fi
}

expect_no_manifest() {
  if [ -e "$DIR/latest.json" ]; then not_ok "$1: gravou latest.json"; else ok "$1"; fi
}

expect_success "check aceita a tag da versão atual" check "$TAG"
expect_failure "check recusa tag divergente" "diverge" check "v99.0.0"
for tag in "$VERSION" "v1.2" "$TAG-rc.1" "$TAG;ls" ""; do
  expect_failure "check recusa a tag '$tag'" "vX.Y.Z" check "$tag"
done
expect_failure "sem comando, mostra o uso" "Uso:"

new_assets
expect_success "prepare aceita os assets completos" prepare "$TAG" "$DIR" "$REPO"
expected_files="$(sort <<EOF
Chess_Review_${VERSION}_amd64.AppImage
Chess_Review_${VERSION}_amd64.AppImage.sig
Chess_Review_${VERSION}_x64-setup.exe
Chess_Review_${VERSION}_x64-setup.exe.sig
chess-review-windows-x64-portable.zip
latest.json
EOF
)"
if [ "$(find "$DIR" -type f -printf '%f\n' | sort)" = "$expected_files" ]; then
  ok "prepare renomeia sem espaços e mantém os outros assets"
else
  not_ok "prepare renomeia: $(ls "$DIR")"
fi

BASE="https://github.com/$REPO/releases/download/$TAG"
if jq -e --arg version "$VERSION" --arg base "$BASE" \
  --arg windows "$(fake_sig "$APP_KEY_ID" windows)" --arg linux "$(fake_sig "$APP_KEY_ID" linux)" '
  .version == $version
  and .notes == "Chess Review v\($version)"
  and (.pub_date | test("^[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}Z$"))
  and .platforms == {
    "windows-x86_64": {
      signature: $windows,
      url: "\($base)/Chess_Review_\($version)_x64-setup.exe"
    },
    "linux-x86_64": {
      signature: $linux,
      url: "\($base)/Chess_Review_\($version)_amd64.AppImage"
    }
  }' "$DIR/latest.json" >/dev/null; then
  ok "latest.json segue o contrato"
else
  not_ok "latest.json fora do contrato: $(cat "$DIR/latest.json" 2>&1)"
fi

new_assets
expect_failure "prepare recusa tag divergente" "diverge" prepare "v99.0.0" "$DIR" "$REPO"
expect_no_manifest "tag divergente não gera manifesto"
expect_failure "prepare recusa repositório inválido" "dono/repo" prepare "$TAG" "$DIR" "repo"

for asset in "$SETUP" "$APPIMAGE"; do
  new_assets
  rm "$DIR/$asset"
  expect_failure "sem $asset" "$asset" prepare "$TAG" "$DIR" "$REPO"
  expect_no_manifest "sem $asset, nada é gerado"

  new_assets
  rm "$DIR/$asset.sig"
  expect_failure "sem $asset.sig" "$asset.sig" prepare "$TAG" "$DIR" "$REPO"
  expect_no_manifest "sem $asset.sig, nada é gerado"

  new_assets
  echo "  " >"$DIR/$asset.sig"
  expect_failure "$asset.sig vazio" "$asset.sig" prepare "$TAG" "$DIR" "$REPO"
  expect_no_manifest "$asset.sig vazio, nada é gerado"

  new_assets
  fake_sig "$OTHER_KEY_ID" outra >"$DIR/$asset.sig"
  expect_failure "$asset assinado com outra chave" "$OTHER_KEY_ID" prepare "$TAG" "$DIR" "$REPO"
  expect_no_manifest "$asset com outra chave, nada é gerado"

  new_assets
  echo "isto não é uma assinatura" >"$DIR/$asset.sig"
  expect_failure "$asset.sig ilegível" "$asset.sig" prepare "$TAG" "$DIR" "$REPO"
  expect_no_manifest "$asset.sig ilegível, nada é gerado"
done

# is-latest <tag> <mais recente publicada, ou vazio>
expect_latest() {
  local expected="$1" tag="$2" current="$3" got
  got="$("$SCRIPT" is-latest "$tag" "$current" 2>&1)" || true
  if [ "$got" = "$expected" ]; then
    ok "is-latest $tag sobre '$current' é $expected"
  else
    not_ok "is-latest $tag sobre '$current': esperado $expected, veio $got"
  fi
}
expect_latest true "v0.2.0" ""
expect_latest true "v0.2.1" "v0.2.0"
expect_latest true "v0.10.0" "v0.9.9"
expect_latest true "v0.2.0" "v0.2.0"
expect_latest false "v0.2.0" "v0.2.1"
expect_latest false "v0.9.9" "v0.10.0"

exit "$FAILED"

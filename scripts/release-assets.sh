#!/usr/bin/env bash
# Confere a tag e prepara os assets da Release, inclusive o latest.json do updater.
set -euo pipefail

CONF="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)/src-tauri/tauri.conf.json"

fail() {
  echo "release-assets: $1" >&2
  exit 1
}

usage() {
  cat >&2 <<'EOF'
Uso:
  release-assets.sh check <tag>
  release-assets.sh prepare <tag> <dir> <dono/repo>
EOF
  exit 2
}

check_tag() {
  local tag="$1" version
  [[ "$tag" =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]] || fail "a tag '$tag' não está no formato vX.Y.Z"
  version="$(jq -er .version "$CONF")" || fail "versão não encontrada em $CONF"
  [ "$tag" = "v$version" ] || fail "a tag $tag diverge da versão $version do tauri.conf.json"
}

prepare() {
  local tag="$1" dir="$2" repo="$3"
  check_tag "$tag"
  [[ "$repo" =~ ^[A-Za-z0-9._-]+/[A-Za-z0-9._-]+$ ]] || fail "'$repo' não está no formato dono/repo"

  local version="${tag#v}" name
  local setup="Chess Review_${version}_x64-setup.exe"
  local appimage="Chess Review_${version}_amd64.AppImage"

  # Confere tudo antes de mudar qualquer arquivo.
  for name in "$setup" "$appimage"; do
    [ -s "$dir/$name" ] || fail "pacote ausente ou vazio: $name"
    grep -qs '[^[:space:]]' "$dir/$name.sig" || fail "assinatura ausente ou vazia: $name.sig"
  done

  # O GitHub altera nomes com espaço, o que quebraria as URLs do manifesto.
  for name in "$setup" "$appimage"; do
    mv "$dir/$name" "$dir/${name// /_}"
    mv "$dir/$name.sig" "$dir/${name// /_}.sig"
  done
  setup="${setup// /_}"
  appimage="${appimage// /_}"

  jq -n \
    --arg version "$version" \
    --arg pub_date "$(date -u +%Y-%m-%dT%H:%M:%SZ)" \
    --arg base "https://github.com/$repo/releases/download/$tag" \
    --arg setup "$setup" \
    --arg setup_sig "$(cat "$dir/$setup.sig")" \
    --arg appimage "$appimage" \
    --arg appimage_sig "$(cat "$dir/$appimage.sig")" \
    '{
      version: $version,
      notes: "Chess Review v\($version)",
      pub_date: $pub_date,
      platforms: {
        "windows-x86_64": { signature: $setup_sig, url: "\($base)/\($setup)" },
        "linux-x86_64": { signature: $appimage_sig, url: "\($base)/\($appimage)" }
      }
    }' >"$dir/latest.json"
}

case "${1:-}" in
  check)
    [ $# -eq 2 ] || usage
    check_tag "$2"
    ;;
  prepare)
    [ $# -eq 4 ] || usage
    prepare "$2" "$3" "$4"
    ;;
  *) usage ;;
esac

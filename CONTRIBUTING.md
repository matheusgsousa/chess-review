# Contribuindo com o Chess Review

Obrigado pelo interesse em contribuir! Este guia resume a arquitetura do projeto, como rodar os testes e os padrões adotados no repositório.

## Estrutura do projeto

- `crates/core/` — núcleo em Rust puro (parser PGN, cliente UCI, classificação de lances, persistência SQLite, sincronização com a API pública do chess.com, fila de análises e `AppService`).
- `src-tauri/` — casca desktop Tauri 2 (comandos finos, eventos de progresso e auto-updater).
- `ui/` — interface em React + TypeScript + Vite (em português BR). Toda comunicação com o backend passa por [`ui/src/api/tauri.ts`](ui/src/api/tauri.ts); o frontend nunca acessa SQLite nem o Stockfish diretamente.
- `scripts/` — scripts de empacotamento/release e seus testes (`scripts/tests/`).
- `packaging/arch/` — `PKGBUILD` e atalho `.desktop` para Arch Linux.
- `tests/` — partidas PGN de exemplo ([`tests/partidas-exemplo.pgn`](tests/partidas-exemplo.pgn)) e contrato do esquema SQLite ([`tests/esquema-sqlite.md`](tests/esquema-sqlite.md)).

## Como rodar os testes

```bash
# Núcleo Rust (inclui parser PGN, classificação, SQLite, esquema e higiene)
cargo test --workspace --locked

# Formatação e linter Rust
cargo fmt --all --check
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo clippy --workspace --all-targets --locked -- -D warnings

# Frontend React / TypeScript
cd ui && npm ci
npm test
npm run build

# Scripts de Release (requer jq)
bash scripts/tests/release-assets.test.sh
```

> **Nota para Linux sem `webkit2gtk`:** o workspace Cargo raiz exclui `src-tauri` por padrão para permitir testar `crates/core` sem WebKitGTK. Em cada PR para a `main`, o GitHub Actions compila o app completo em Windows e Linux.

## Como rodar o app em desenvolvimento

```bash
cd ui && npm install
npm run tauri dev
```

Para testar o motor sem embutir o binário, basta ter o Stockfish no `PATH` ou selecionar o executável em **Configurações**.

## Convenções e regras do repositório

1. **Commits convencionais:** use prefixos como `feat(core): ...`, `fix(ui): ...`, `docs: ...`, `test(core): ...`.
2. **Privacidade e segurança:** este repositório é público. **Nunca** inclua dados pessoais, nomes de usuário reais, partidas reais, UUIDs reais, chaves privadas, tokens, arquivos `.env` ou bancos `.db` em código, testes ou fixtures. Use sempre nomes fictícios (`JogadorA`, `JogadorB`).
3. **Banco de dados:** qualquer alteração no esquema SQLite em `crates/core/src/store.rs` exige atualizar [`tests/esquema-sqlite.md`](tests/esquema-sqlite.md) no mesmo PR (validado por `cargo test --workspace`).
4. **Queries SQL:** sempre parametrizadas (`rusqlite::params!`), nunca por concatenação de strings.

## Licença

Ao contribuir, você concorda que suas contribuições serão disponibilizadas sob a mesma licença do projeto: **PolyForm Noncommercial License 1.0.0** (veja [`LICENSE`](LICENSE)).

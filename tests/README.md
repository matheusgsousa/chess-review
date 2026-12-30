# Testes e Dados de Exemplo

Esta pasta reúne artefatos públicos para testar o **Chess Review** — tanto manualmente no aplicativo quanto nas suítes automatizadas.

## 1. Testar o app em 1 minuto (sem conta no chess.com)

1. Abra o **Chess Review** e vá em **Partidas → Importar PGN → Escolher arquivo .pgn...**.
2. Selecione [`partidas-exemplo.pgn`](partidas-exemplo.pgn) (contém 3 partidas fictícias: `JogadorA` vs `JogadorB`, com abertura reconhecida, lances táticos e relógio).
3. Mude o filtro **Período** para **Tudo** caso as datas do arquivo estejam fora da janela dos últimos 7 dias.
4. Clique em **Analisar** em qualquer linha (ou em **Analisar pendentes em lote**) e abra a **Revisão**.

## 2. Contrato público do banco SQLite

- [`esquema-sqlite.md`](esquema-sqlite.md): especifica tabelas, colunas, tipos, nulabilidade e chaves estrangeiras de `chess-review.db`. É validado automaticamente em [`crates/core/tests/banco_de_dados.rs`](../crates/core/tests/banco_de_dados.rs).

## 3. Rodar as suítes automatizadas

```bash
# Núcleo Rust (inclui parser PGN, UCI, classificação, SQLite, esquema e higiene)
cargo test --workspace --locked

# Frontend React / TypeScript (Vitest)
cd ui && npm ci && npm test

# Scripts de Release (precisa do jq)
bash scripts/tests/release-assets.test.sh
```

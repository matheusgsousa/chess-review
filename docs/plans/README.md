# Planos de implementação

Cada spec aprovada em [../specs/](../specs/README.md) pode ter um plano passo a passo aqui, com o mesmo nome: `docs/plans/<AAAA-MM-DD>-<feature>.md`. A spec diz **o quê** e **por quê**; o plano diz **como**, em fatias pequenas e verificáveis.

Rascunhos, scripts de investigação e o `handoff.md` não entram aqui. Eles ficam em `.agent-workspace/`, que é ignorado pelo Git.

## Índice

| Plano | Status |
|---|---|
| [P5: UI e camada de aplicação](2026-12-22-p5-tauri-ui.md) | Concluído |
| [P6: Releases plug-and-play](2026-12-22-p6-plug-and-play-releases.md) | Concluído |
| [P7: Atualização pelo app](2026-12-22-p7-auto-updater.md) | Concluído, com itens não verificados em uso real |
| [P8: Visual novo, barra lateral e Revisão](2026-12-23-p8-redesign-revisao.md) | Concluído, com itens não verificados no app real |
| [P9: Partidas, sincronização por período e análise em lote](2026-12-23-p9-redesign-partidas.md) | Concluído |
| [P10: Dashboard](2026-12-23-p10-redesign-dashboard.md) | Concluído |
| [P11: Classificações especiais e Capivarada](2026-12-23-p11-classificacoes-especiais.md) | Concluído |
| [P12: Período em Partidas, 7 dias no Dashboard e sincronização atual](2026-12-25-p12-periodo-e-sincronizacao.md) | Não iniciado |

## Template de plano

```markdown
# Plano: <título da feature>

- **Spec:** docs/specs/<AAAA-MM-DD>-<feature>.md
- **Status:** Em implementação | Concluído

## Fatias (TDD: Red → Green)

1. [ ] <comportamento observável> — teste: <arquivo/seam> — comando: <como rodar>
2. [ ] ...

## Verificação final

- [ ] Suíte completa: <comando>
- [ ] Critérios de aceite da spec conferidos um a um
```

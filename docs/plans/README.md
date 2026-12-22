# Planos de implementação

Cada spec aprovada em [../specs/](../specs/README.md) pode ter um plano passo a passo aqui, com o mesmo nome: `docs/plans/<AAAA-MM-DD>-<feature>.md`. A spec diz **o quê** e **por quê**; o plano diz **como**, em fatias pequenas e verificáveis.

Rascunhos, scripts de investigação e o `handoff.md` não entram aqui. Eles ficam em `.agent-workspace/`, que é ignorado pelo Git.

## Template de plano

```markdown
# Plano: <título da feature>

- **Spec:** docs/specs/<AAAA-MM-DD>-<feature>.md
- **Status:** Em andamento | Concluído

## Fatias (TDD: Red → Green)

1. [ ] <comportamento observável> — teste: <arquivo/seam> — comando: <como rodar>
2. [ ] ...

## Verificação final

- [ ] Suíte completa: <comando>
- [ ] Critérios de aceite da spec conferidos um a um
```

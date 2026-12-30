# Specs (Spec-Driven Development)

Toda feature — ou porção/fatia de uma feature maior, quando houver múltiplos pontos que podem ser atacados um por um para fechar um escopo único — deve ter sua especificação registrada aqui antes da implementação (`AAAA-MM-DD-<nome-da-feature>.md`), servindo como histórico e contrato rastreável entre os agentes (`Planner`, `Implementer`, `Reviewer`, `QA`, `Docs Agent`, `Ops Agent`).

## Índice

| Spec | Status |
|---|---|
| [Design geral e MVP (P1 a P5)](2026-12-21-chess-review-design.md) | Aprovada |
| [P5: UI e camada de aplicação](2026-12-22-p5-tauri-ui.md) | Implementada |
| [P6: Releases plug-and-play](2026-12-22-p6-plug-and-play-releases.md) | Implementada |
| [P7: Atualização pelo app](2026-12-22-p7-auto-updater.md) | Implementada, com itens não verificados em uso real |
| [Redesign: visão geral (P8 a P10)](2026-12-23-redesign-visao-geral.md) | Implementada |
| [P8: Visual novo, barra lateral e Revisão](2026-12-23-p8-redesign-revisao.md) | Implementada, com itens não verificados no app real |
| [P9: Partidas, sincronização por período e análise em lote](2026-12-23-p9-redesign-partidas.md) | Implementada |
| [P10: Dashboard](2026-12-23-p10-redesign-dashboard.md) | Implementada |
| [P11: Classificações especiais e Capivarada](2026-12-23-p11-classificacoes-especiais.md) | Implementada |
| [P12: Período em Partidas, 7 dias no Dashboard e sincronização atual](2026-12-25-p12-periodo-e-sincronizacao.md) | Implementada |

## Template obrigatório de Spec

```markdown
# Spec: <título da feature ou porção>

- **Data:** AAAA-MM-DD
- **Status:** Draft | Aprovada | Em implementação | Implementada

## 1. Contexto
<Onde isso roda, stack, constraints (restrições), ambiente, dependências e estado atual do sistema relacionado à mudança.>

## 2. Requisitos
<O que deve existir no comportamento final.>

## 3. Não-requisitos
<O que não faz parte do escopo e evita feature creep.>

## 4. Critérios de aceite
<Lista objetiva e verificável de como validar que terminou.>

## 5. Contrato
<Shape de API/CLI/manifestos, formatos de resposta, rotas, autorização exigida, interfaces públicas (seams) e erros.>

## 6. Plano de testes
<Como verificar: seams para o TDD do Implementer, casos de autorização/erro e fluxo fim a fim para o QA.>
```

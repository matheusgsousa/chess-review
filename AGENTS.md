# AGENTS.md: chess-review

Instruções para qualquer agente de IA neste repositório. Esta é a fonte única: `CLAUDE.md` e `GEMINI.md` apenas apontam para cá.

## Objetivo

App desktop (Windows e Linux) que gera revisão lance a lance de partidas do chess.com (Forçado, Livro, Brilhante, Grande lance, Melhor, Excelente, Bom, Imprecisão, Chance perdida, Erro e Capivarada) com Stockfish. O perfil do chess.com é informado por quem usa o app, em Configurações, sem valor padrão. Spec: [docs/specs/2026-12-21-chess-review-design.md](docs/specs/2026-12-21-chess-review-design.md).

## Stack

- Rust (workspace Cargo: `crates/core`, `src-tauri`) + Tauri 2; UI em React + TypeScript + Vite (português BR).
- SQLite local (`rusqlite`); Stockfish via UCI (o 19 vem embutido nos pacotes de Release, e o usuário pode escolher outro); API pública do chess.com (somente leitura).
- Atualização pelo app com `tauri-plugin-updater`, a partir do `latest.json` da Release. As Releases são publicadas só pelo GitHub Actions ([README.md](README.md#como-publicar-uma-versão)).

## Como rodar localmente

```bash
cd ui && npm install
npm run tauri dev   # no Windows
```

O app não exige variáveis de ambiente, por isso não há `.env.example`. Nunca leia nem grave o `.env` real.

## Como testar

```bash
cargo test --workspace        # núcleo Rust
bash scripts/tests/release-assets.test.sh   # script da Release (precisa do jq)
cd ui && npm test             # UI
```

O `src-tauri` não compila no container, por falta do `webkit2gtk`. Quem o compila é o CI (`.github/workflows/ci.yml`), em Windows e Linux, em cada PR para a `main`. No container, rode o `npm` numa cópia de `ui/`, nunca na própria pasta, porque o `package-lock.json` é compartilhado com o Windows.

## Estrutura

- `crates/core/`: lógica pura (PGN, UCI, classificação, SQLite, sync, fila de análises `AnalysisQueue`, regras de atualização).
- `src-tauri/`: comandos e eventos Tauri finos.
- `ui/`: frontend React. Em `ui/src/`:
  - `api/tauri.ts`: único arquivo que fala com o Tauri.
  - `screens/`: Dashboard, Partidas, Revisão e Configurações.
  - `components/`: `dashboard/` (KPIs, evolução da precisão, distribuição de lances e aberturas), `games/` (partidas, filtros, tabela e `BatchBar`), `layout/` (barra lateral), `review/` (partes da Revisão) e `ui/` (peças, ícones, controle segmentado e selo da classe).
  - `lib/`: posição, formatos, classes dos lances (`moveClass.ts`), filtros e contadores de partidas (`games.ts`), sincronização (`sync.tsx`) e a análise em andamento (`analysis.tsx`).
  - `styles/`: `tokens.css` (cores e medidas) e `app.css`.
  - `assets/pieces/`: peças em SVG e a licença delas.
- `scripts/`: `release-assets.sh` (confere a tag, renomeia os pacotes e gera o `latest.json`), seus testes em `scripts/tests/` e o script do Windows, que só gera pacotes locais sem assinatura.
- `packaging/arch/`: pacote Arch.
- `.github/workflows/`: `ci.yml` (PR e `main`, sem secrets) e `release.yml` (tag `vX.Y.Z`).
- `docs/`: specs, planos, decisões e dicionário do banco ([docs/banco-de-dados.md](docs/banco-de-dados.md)).

## Guardrails de Segurança e Arquitetura

Regras e restrições básicas inegociáveis neste repositório (qualquer violação deve ser bloqueada na implementação e reprovada no review):

- **Sem concatenação SQL:** nunca monte queries SQL com concatenação ou interpolação de strings; use sempre queries parametrizadas ou métodos seguros do ORM.
- **Nunca acessar banco direto do frontend:** o frontend/client jamais abre conexão ou consulta o banco de dados diretamente; tudo passa pela API/backend.
- **Toda rota exige autorização customizada:** todo endpoint/rota exige autenticação e verificação explícita de autorização no backend (*default-deny*). Rotas públicas devem ser declaradas e documentadas como exceção explícita.
- **Sem secrets ou acesso direto ao banco de dados no client:** zero chaves privadas, connection strings, tokens ou segredos expostos no código client-side ou commitados no repositório (use variáveis de ambiente e documente apenas placeholders em `.env.example`).
- **Sem dados pessoais:** o repositório é público. Nenhum dado pessoal ou perfil real (nome, usuário do chess.com, e-mail, avatar, URL, uuid, data ou rating de partida real) em código, testes, fixtures ou docs; use nomes fictícios (`JogadorA`, `JogadorB`).

## Spec-Driven Development (SDD)

Toda feature (ou porção de uma feature maior, atacada uma por uma para fechar um escopo único) começa por uma **spec** versionada no Git em [docs/specs/](docs/specs/README.md) (`docs/specs/<AAAA-MM-DD>-<feature>.md`) para manter histórico e rastreabilidade entre múltiplos agentes. Toda spec deve conter obrigatoriamente:

- **Contexto:** onde isso roda, stack, constraints (restrições), ambiente e dependências.
- **Requisitos:** o que deve existir.
- **Não-requisitos:** o que não faz parte e evita *feature creep*.
- **Critérios de aceite:** como validar que terminou.
- **Contrato:** shape de API/CLI/manifestos, formatos de resposta e *seams* públicos.
- **Plano de testes:** como verificar e validar a funcionalidade.

## Fluxo de Implementação (TDD)

Toda implementação de feature, mudança de comportamento ou correção de bug neste projeto **deve** seguir Test-Driven Development usando as skills `tdd` e `codebase-design`:

1. **Testar o propósito pela interface pública (*seams*):** os testes devem validar o comportamento e o propósito da feature definidos no **Contrato** e no **Plano de testes** da spec através da interface pública (*seam*), nunca detalhes internos de implementação. Para desenhar módulos profundos e interfaces testáveis, consulte a skill `codebase-design`.
2. **Fatias verticais (Red → Green), uma por vez:**
   - **RED:** escreva **um** teste que expresse o comportamento esperado da feature e rode o comando da seção [Como testar](#como-testar) para **ver o teste falhar** pelo motivo esperado. Nunca escreva todos os testes em lote antes da implementação.
   - **GREEN:** escreva apenas o código mínimo para fazer esse teste passar e rode os testes para confirmar que passou.
3. **Garantir testes funcionais na suíte inteira:** uma feature ou correção só está pronta quando o comando de testes do projeto é executado de verdade e **toda a suíte passa** sem erros. Nunca declare um trabalho concluído dizendo que "deve funcionar" sem rodar os testes.

## Agentes e Papéis

Este projeto utiliza agentes com responsabilidades definidas (acionáveis em pipeline completo ou individualmente sob demanda via skill `agent-team`):

- **Planner:** cria o plano e escreve a spec em `docs/specs/` seguindo **Spec-Driven Development** (`Contexto` — onde roda, stack, constraints; `Requisitos` — o que deve existir; `Não-requisitos` — o que não faz parte e evita *feature creep*; `Critérios de aceite` — como validar que terminou; `Contrato` — shape de API/CLI e *seams*; `Plano de testes` — como verificar). Quando uma entrega tem múltiplos pontos ou porções, cria uma spec para cada feature/porção para fechar um escopo único por vez.
- **Implementer:** escreve e edita código guiado pela spec, pelo ciclo TDD (`tdd` + `codebase-design`) e pelos Guardrails de Segurança e Arquitetura.
- **Reviewer:** analisa os diffs e aponta riscos (conformidade com a spec, aderência aos guardrails de SQL/auth/client/secrets e qualidade dos testes).
- **QA:** valida o fluxo fim a fim contra os critérios de aceite e o plano de testes da spec.
- **Docs Agent:** escreve e atualiza `README.md`, `CHANGELOG.md` e documentação em `docs/`.
- **Ops Agent:** monitora e sugere mitigação de incidentes, riscos de deploy, variáveis de ambiente e saúde operacional.

**Fluxo padrão dos agentes:**

- **Despacho automático por papel.** Em toda feature ou porção, o agente principal é o orquestrador e aciona, sem o usuário pedir, o papel de cada fase (Planner, Implementer, Reviewer, QA, Docs Agent, Ops Agent). Se o harness tem subagentes (no Claude Code, a ferramenta `Agent`), cada fase é um subagente novo, que recebe o contrato do papel (skill `agent-team`), a spec, o plano, a branch e o PR. Sem subagentes, o agente assume o papel e anuncia a troca (`**Papel: <nome>**`). Esta instrução vale como o pedido do usuário para usar subagentes. Só o orquestrador fala com o usuário: perguntas de um subagente voltam no relatório dele.
- **Parada obrigatória antes do Implementer.** Spec e plano aprovados não autorizam o código. Antes do Implementer, o orquestrador resume o que vai ser feito e pede o sinal do usuário pela ferramenta de perguntas do harness (`AskUserQuestion` no Claude Code). Sem o sinal, o Implementer não começa. Specs, planos e documentos seguem sem essa parada.

1. **Planejar:** Orquestrador abre a branch; Planner escreve a spec e o plano, roda a suíte, faz commit/push; Orquestrador abre o PR normal.
2. **Parada:** Orquestrador resume a porção com a URL do PR e pede o sinal do usuário antes de qualquer código.
3. **Executar e validar:** Implementer → QA → Docs Agent → Ops Agent → Reviewer (TDD fatia a fatia no Implementer; Reviewer uma vez, no PR inteiro, no head final). Mudanças pequenas sem spec seguem o fluxo curto `Implementer → Reviewer → merge`.
4. **Integrar:** com `## Reviewer: APROVADO` no head atual (e CI verde, se houver `.github/workflows/`), Orquestrador faz o merge na `main` e apaga a branch.

## Fluxo de Git

- **Autorização permanente de commit e push:** sim (concedida pelo usuário em 2026-12-21)

Com `sim`, o usuário concedeu, neste repositório, a autorização permanente para o fluxo descrito logo abaixo (commits e pushes nas branches de trabalho, abertura e comentários no PR, merge na `main` e remoção da branch da porção). Com `não`, cada commit e push pede autorização na conversa. Só o usuário muda a linha, e um pedido dele na conversa prevalece sobre ela.

1. **Branch por porção:** `<tipo>/<slug>` (ex.: `feat/minha-feature` a partir de `docs/specs/<AAAA-MM-DD>-minha-feature.md`). Nada vai direto para a `main`.
2. **Commit e push por etapa verificada:** rode o comando de testes do projeto (toda a suíte verde) antes de cada commit e envie para o remoto. Nunca faça commit ou push de fatia em Red (fica só no disco e no handoff).
3. **PR normal logo após o primeiro push:** `gh pr create --base main --head <tipo>/<slug> --title "<tipo>(<escopo>): <resumo>" --body-file .agent-workspace/pr-body.md`.
4. **Veredito e relatórios no PR:** Reviewer lê `gh pr diff <n>` e publica `## Reviewer: APROVADO` ou `## Reviewer: REPROVADO` com o `Head` via `gh pr comment`. QA e Ops publicam `## QA: PASS|FAIL` e `## Ops: OK|RISCOS`.
5. **Merge:** com `## Reviewer: APROVADO` no `Head` atual (e CI verde se houver `.github/workflows/`), integre com `gh pr merge <n> --merge --delete-branch --match-head-commit <sha>` e volte para a `main` atualizada.
6. **Nunca:** push direto na `main`, `git push --force`, `--no-verify`, rebase de commits já enviados, `git add -A` sem conferir `git status`, ou commit de `.agent-workspace/`, `.env` e credenciais.

## Catálogo de Skills

Skills instaladas globalmente pelo `agent-kit`. Acione a skill correspondente sempre que a situação se aplicar. Se o seu harness não carregar skills nativamente, leia `~/.agents/skills/<nome>/SKILL.md` (ou `/workspaces/agent-kit/skills/<nome>/SKILL.md` para skills próprias do kit) e siga as instruções.

| Skill | Quando usar |
|---|---|
| `grill-me` (+ `grilling`) | Antes de planejar ou escrever a spec de qualquer pedido vago ou decisão com mais de um caminho razoável (uma pergunta por vez, com recomendação). As perguntas vão pela ferramenta de perguntas do harness (`AskUserQuestion` no Claude Code), com a opção recomendada primeiro e até 4 perguntas por chamada. |
| `agent-team` | Para executar o fluxo Spec-Driven Development com os 6 agentes (`Planner`, `Implementer`, `Reviewer`, `QA`, `Docs Agent`, `Ops Agent`) em pipeline ou acionar qualquer um deles sob demanda. |
| `tdd` | **Obrigatória** para o `Implementer` ao codificar qualquer feature ou corrigir qualquer bug: ciclo Red → Green em fatias verticais nos *seams* públicos. |
| `codebase-design` | Ao desenhar contratos, módulos profundos (*deep modules*), interfaces pequenas e *seams* testáveis. |
| `start-project` | Ao iniciar este projeto no padrão do `agent-kit` ou para sincronizar este `AGENTS.md` com novas regras, guardrails e skills do kit (`/workspaces/agent-kit/templates/project/`). |
| `handoff` | Ao começar ou retomar trabalho (leia `.agent-workspace/handoff.md`, se existir) e ao pausar ou trocar de agente (`kit handoff --repo <nome> --note "..."`). |
| `dotnet-best-practices` | Referência complementar para projetos .NET/C# (as convenções deste `AGENTS.md` prevalecem quando forem mais específicas). |
| `superpowers` | Conjunto de engenharia (`brainstorming`, `writing-plans`, `systematic-debugging`, `verification-before-completion`). Use a skill correspondente a cada etapa do trabalho. |

## Convenções

- Commits convencionais (`feat(core): ...`); `cargo fmt` e `cargo clippy` limpos; UI nunca acessa SQLite nem o motor.
- As práticas gerais estão no agent-kit (`/workspaces/agent-kit/knowledge/`). Este arquivo prevalece quando for mais específico.

## Documentação

- [docs/README.md](docs/README.md): índice
- Banco de dados: [docs/banco-de-dados.md](docs/banco-de-dados.md)
- Specs (SDD): [docs/specs/](docs/specs/README.md)
- Planos: [docs/plans/](docs/plans/README.md)
- Rascunhos, scratch e `handoff.md`: `.agent-workspace/` (ignorado pelo Git, nunca commitado)
- Decisões: [docs/decisions/](docs/decisions/README.md)

## Regras

- Não faça commit nem push sem autorização: na conversa ou pela linha de [Fluxo de Git](#fluxo-de-git).
- Não grave segredos no repositório.

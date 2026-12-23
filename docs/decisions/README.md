# Decisões

Uma entrada por decisão relevante, mais recentes no topo:

```markdown
## AAAA-MM-DD: <título>

**Contexto.** <o problema>
**Decisão.** <o que foi escolhido>
**Alternativas descartadas.** <o quê e por quê>
**Consequências.** <o que muda, o que fica mais difícil>
```

## 2026-12-23: Contrato de comandos mantido e estendido no redesign

**Contexto.** O pacote de redesign espera um backend com outro contrato, em `camelCase`.
**Decisão.** Manter os comandos Tauri em `snake_case` e acrescentar campos ao payload da revisão. Na P8, nenhum comando mudou de nome ou de parâmetros.
**Alternativas descartadas.** Trocar o backend pelo contrato do pacote: reescreve comandos que funcionam e perde funções que o pacote não tem, como atualização e cancelar análise.
**Consequências.** Cada componente do pacote precisa ser adaptado. Conversões, como a avaliação do ponto de vista das brancas, ficam no core.

## 2026-12-23: Peças Cburnett sob a licença BSD de 3 cláusulas

**Contexto.** O tabuleiro usava símbolos Unicode, que variam com a fonte do sistema e podem virar emoji no Windows.
**Decisão.** Usar os 12 SVG do conjunto Cburnett, que o autor oferece sob GFDL, BSD ou GPL, pela BSD de 3 cláusulas.
**Alternativas descartadas.** Símbolos Unicode, pelo motivo acima.
**Consequências.** O aviso da licença precisa acompanhar o código e os pacotes: está em `ui/src/assets/pieces/LICENSE.txt` e em **Configurações → Créditos e licenças**.

# Pasta de gravações (exemplo / reserva de lugar)

As gravações reais ficam em `Gravacoes/YYYY-MM-DD/`, com um ficheiro por
corte, por exemplo:

```text
Gravacoes/
  2026-12-08/
    2026-12-08_06-00-00_mix.mp3
    2026-12-08_07-00-00_mix.mp3
    2026-12-08_08-00-00_loopback.mp3
```

## Regras

- **As gravações reais NÃO são commitadas.** São prova de censura/
  auditoria, podem ter horas de áudio e pesar gigabytes. O `.gitignore`
  exclui `Gravacoes/` inteira.
- Esta pasta (`fixtures/gravacoes/`) existe só para documentar o layout
  e para os testes apontarem para aqui sem depender de áudio real.
- **Não suba áudios reais para este repositório** — nem músicas, nem
  spots, nem trechos de gravação do ar. Para testar, use ficheiros
  curtos gerados localmente (ver `docs/EXECUCAO.md`, "Testar sem ir ao ar").
- Cada ficheiro de gravação regista o seu próprio SHA-256 num índice
  (`gravacoes.json` / SQLite) no momento do fecho, para detetar
  adulteração posterior (guia §6.5).
- Nome do ficheiro: `YYYY-MM-DD_HH-MM-SS_fonte.mp3`, em que `fonte` é
  `mix`, `loopback` ou `mix+loopback` (guia §6.2).

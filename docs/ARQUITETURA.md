# Arquitetura — Record It!

> Camadas, comandos Tauri, estado, ficheiros e decisões. Para o "o quê"
> e o "para quê", ver `README.md`. Para os relatórios em detalhe, ver
> `docs/RELATORIOS.md`.

---

## 1. Visão geral — as camadas

```text
┌─────────────────────────────────────────────────────────────┐
│ UI — React 18 + TypeScript 5 + Vite 5  (src/)               │
│  App.tsx (abas) → PainelGravacao · LinhaDoTempo · Relatorios│
│  lib/api.ts — única ponte para o backend (invoke)           │
├─────────────────────────────────────────────────────────────┤
│ Comandos Tauri (IPC fino) — src-tauri/src/lib.rs            │
│  7 comandos, sem lógica de rádio; delegam no radio-core    │
├─────────────────────────────────────────────────────────────┤
│ radio-core — crate Rust pura (dependência git / path)       │
│  play_log · track · ecad · recorder · parser .txt · scheduler│
├─────────────────────────────────────────────────────────────┤
│ Adaptadores de plataforma (no core, via traits)             │
│  Windows: entrada (sem loopback) · Linux: monitor           │
└─────────────────────────────────────────────────────────────┘
```

### 1.1 Regras das camadas (guia §3.2 — não-negociáveis)

1. **A UI só desenha estado.** Nenhum cálculo de rádio, nenhum acesso
   a ficheiros, nenhuma regra de ECAD no React. A UI chama comandos e
   mostra o resultado.
2. **Os comandos Tauri são finos.** Validam os argumentos, chamam o
   `radio-core` (ou fazem I/O simples de ficheiros) e devolvem o
   resultado. Não há "lógica de rádio" no `lib.rs`.
3. **O `radio-core` nunca importa Tauri nem chama API de SO.** Tudo o
   que depende da plataforma passa por um `trait` (`AudioSink`,
   `Clock`, `FileStore`). É por isso que o mesmo core serve ao Play
   It!, ao Make It! e ao Record It!.
4. **Um único caminho canónico por ação.** "Iniciar gravação", "gerar
   relatório de auditoria" e "calcular hash" têm um comando cada — a UI, uma
   futura automação e um futuro atalho chamam o mesmo comando.
5. **Tudo offline.** Nenhuma chamada de rede no runtime; nenhuma
   telemetria; nenhum download em build sem avisar.

---

## 2. Frontend (`src/`)

### 2.1 `src/lib/api.ts` — a única ponte para o backend

Todos os `invoke()` vivem aqui, com tipos TypeScript que espelham os
tipos do `radio-core` / do `lib.rs`. Os componentes nunca chamam
`invoke()` diretamente — importam as funções deste ficheiro.

Tipos principais:

| Tipo TS | Corresponde a | Notas |
|---|---|---|
| `EcadRecord` | `radio_core::ecad::EcadRecord` | Campos em snake_case: `data_hora`, `titulo`, `artista`, `album`, `genero`, `duracao_segundos`, `codigo`, `sha256` |
| `GravacaoInfo` | `GravacaoInfo` (lib.rs) | `nome`, `caminho`, `tamanho_bytes`, `modificado_em` |
| `ConfigGravacao` | `ConfigGravacao` (lib.rs) | `fonte`, `formato`, `bitrate_kbps`, `corte_minutos`, `pasta`, `retencao_dias` |
| `LinhaComprovante` | `LinhaComprovante` (lib.rs) | Linha do comprovante de anunciante |

> TODO (a confirmar com o `radio-core`): os nomes e os campos de
> `EcadRecord` são os assumidos neste scaffold a partir do contrato.
> Se a definição real divergir, o ajuste é feito aqui e no `lib.rs` —
> os componentes não mudam.

Funções: `gerarRelatorioEcad`, `gerarRelatorioCsv`,
`gerarComprovanteCsv`, `calcularHash`, `listarGravacoes`,
`iniciarGravacao`, `pararGravacao`, mais `descarregarTexto` (utilitário
local, sem Tauri, para guardar `.csv` no disco).

### 2.2 Componentes

| Componente | Responsabilidade | Estado |
|---|---|---|
| `App.tsx` | 3 abas (Gravação / Linha do tempo / Relatórios) + rodapé com o aviso "a gravação é prova" | Aba ativa |
| `PainelGravacao.tsx` | Controlos do guia §6.2 + estado gravando/parado + tempo decorrido | Local (React): fonte, formato, bitrate, corte, pasta, retenção, segundos, ficheiro atual |
| `LinhaDoTempo.tsx` | Linha do tempo por hora + tabela do log + salto para o segundo | Local: item selecionado, segundo atual |
| `Relatorios.tsx` | Botões de relatório de auditoria (CSV), comprovante CSV, cálculo de hash | Local: resultados, erros, último CSV gerado |

O estado da **sessão de gravação** (a sério) vive no backend
(`EstadoApp`, ver §3.3). O estado do **tempo decorrido** vive no
frontend (um `setInterval` de 1 s) — é só exibição; a fonte da verdade
da sessão é o backend.

### 2.3 Estilo

`src/styles.css`: tema claro por omissão (`color-scheme: light`), com
variáveis CSS aplicadas por `src/lib/tema.ts` (temas Claro, Escuro,
Estúdio, Alto contraste e Personalizado; a escolha do operador persiste
em `localStorage`). O vermelho REC (`#dc2626`) marca a gravação; música,
comercial, vinheta e hora certa têm cores próprias na linha do tempo.

---

## 3. Backend Tauri (`src-tauri/`)

### 3.1 `Cargo.toml`

- `tauri = "2"` (sem features extra — só o núcleo).
- `serde` + `serde_json` (serialização dos comandos).
- `radio-core = { git = "https://github.com/therobertojr/radio-core", branch = "main" }`
  — alternativa local por path documentada no `README.md` §3.1 e no
  próprio `Cargo.toml`.
- `[lib] name = "record_it_lib"`, `crate-type = ["staticlib",
  "cdylib", "rlib"]` (padrão Tauri 2).
- `build.rs`: `tauri_build::build()`.
- `main.rs`: só chama `record_it_lib::run()` (com
  `windows_subsystem = "windows"` em release, para não abrir consola
  no Windows).

### 3.2 `tauri.conf.json`

- `identifier`: `com.therobertojr.recordit`
- `productName`: `Record It!`, versão `0.1.0`
- `build.devUrl`: `http://localhost:1420` (Vite); `frontendDist`: `../dist`
- `bundle.targets`: `["msi", "deb", "appimage"]` — Windows `.msi`,
  Linux `.deb` + `.AppImage`
- `bundle.category`: `Multimedia`
- `capabilities/default.json`: só `core:default` — a leitura de
  ficheiros é feita no lado Rust (comandos), por isso o frontend não
  precisa do plugin `fs`.

### 3.3 Comandos Tauri (`src-tauri/src/lib.rs`)

| Comando | Argumentos | Devolve | Delegação |
|---|---|---|---|
| `gerar_relatorio_ecad` | `entradas: Vec<EcadRecord>` | `Result<String, String>` (conteúdo `.exp`) | `validate_ecad_record` + `to_exp_line` (radio-core) por registo; falha num registo → relatório não emitido — **em pausa, não é oferecido na UI (decisão da emissora, 08/12/2026; ver `docs/RELATORIOS.md` §2.4)** |
| `gerar_relatorio_csv` | `entradas: Vec<EcadRecord>` | `Result<String, String>` (CSV) | Gerado localmente em Rust puro (RFC 4180) |
| `gerar_comprovante_csv` | `linhas: Vec<LinhaComprovante>` | `Result<String, String>` (CSV) | Gerado localmente em Rust puro |
| `calcular_hash` | `caminho: String` | `Result<(String, String), String>` = `(sha256, md5)` | `radio_core::track::hash_file` |
| `listar_gravacoes` | `pasta: String` | `Result<Vec<GravacaoInfo>, String>` | `std::fs::read_dir` (só `.mp3/.aac/.opus/.m4a/.wav`); pasta inexistente → lista vazia |
| `iniciar_gravacao` | `config: ConfigGravacao` | `Result<String, String>` (mensagem) | **ESQUELETO** — valida e guarda a sessão; captura real é o Prompt 5 |
| `parar_gravacao` | — | `Result<String, String>` (resumo) | Encerra a sessão em memória; no v1 fecha o ficheiro e regista o SHA-256 |

Estado da sessão: `EstadoApp { sessao: Mutex<Option<SessaoGravacao>> }`,
gerido com `tauri::Builder::manage`. A sessão guarda a configuração,
o início (época Unix, UTC) e o nome do ficheiro atual. **A sessão vive
só em memória** — se a aplicação fechar, a sessão perde-se (o que é
correto para um esqueleto: não há ficheiro real para retomar).

### 3.4 Funções puras (sem core, sem SO, com testes)

- `civil_de_epoch` — segundos Unix (UTC) → (ano, mês, dia, hora, min,
  seg), algoritmo civil-a-partir-de-dias, só `std`. Sem dependência de
  crate de datas.
- `nome_ficheiro_gravacao` — `YYYY-MM-DD_HH-MM-SS_fonte.ext`
  (guia §6.2).
- `csv_campo` — escape RFC 4180.
- `caminho_gravacoes_do_dia` — `<pasta>/YYYY-MM-DD/`.

Testes (`cargo test`, no fim do `lib.rs`): conversão de data para
2026-12-08T06:00:00Z, nomes de ficheiro, escape CSV, CSV vazio,
`.exp` vazio, pasta inexistente e listagem só-de-áudio (pasta
temporária). Os testes evitam construir `EcadRecord` (campos por
confirmar no core) e testam as funções puras e os caminhos que não
dependem do core.

### 3.5 Contrato com o radio-core — assinaturas assumidas

O `radio-core` está a ser construído em paralelo e estava vazio quando
este scaffold foi escrito. As assinaturas usadas no `lib.rs` são as
**assumidas a partir do contrato** (nomes exatos, sem inventar outra
API) e estão marcadas com TODO no cabeçalho do ficheiro:

- `validate_ecad_record(&EcadRecord) -> Result<(), String>`
- `to_exp_line(&EcadRecord) -> Result<String, String>`
- `hash_file(&Path) -> Result<(String, String), String>`, par `(sha256, md5)`
- Campos de `EcadRecord`: `data_hora`, `titulo`, `artista`, `album`,
  `genero`, `duracao_segundos`, `codigo`, `sha256`

Se alguma assinatura ou campo divergir da definição real do
`radio_core`, o ajuste é feito **só** no `lib.rs` e no `src/lib/api.ts`.

Outros nomes do contrato, ainda não usados neste scaffold (v1):
`play_log::{PlayLog, PlayLogEntry}` (ler o log do dia),
`track::{compute_sha256, compute_md5, Track}` (cadastro de faixas).

---

## 4. Dados — ficheiros no disco

```text
<PastaDeTrabalhoDaEmissora>/
  Gravacoes/
    2026-12-08/
      2026-12-08_06-00-00_loopback.wav  ← corte de 1 h, fonte loopback (Linux)
      2026-12-08_07-00-00_loopback.wav
  radio.db            ← SQLite (índice; tabelas play_log, tracks,
  │                       recordings, users — ver guia §7)
  gravacoes.json      ← índice legível das gravações (SHA-256 no fecho)
  pastas.json         ← espelho legível das pastas registadas
```

- **A pasta é a verdade** para o áudio; o SQLite é índice. Nunca um
  formato binário proprietário como única fonte da grade ou do log.
- As gravações **não são commitadas** (ver `fixtures/gravacoes/README.md`
  e o `.gitignore`).
- O nome do ficheiro de gravação é `YYYY-MM-DD_HH-MM-SS_fonte.ext`,
  com `fonte` = `loopback` (só no Linux) ou `entrada`. As fontes
  `mix`/`mix+loopback` não existem: o mix grava-se no Play It!.

---

## 5. Decisões registadas

| Decisão | Motivo | Alternativa descartada |
|---|---|---|
| Tauri 2 + Rust + React/TS | Binário leve, startup rápido, WebView nativo; UI web itera depressa (guia §3.1) | Electron (pesado, risco de engasgo no áudio) |
| Comandos Tauri finos, lógica no core | O mesmo core serve aos 3 módulos; UI substituível (guia §3.2) | Lógica no frontend ou nos comandos |
| MP3 por defeito na gravação | Compatibilidade — é o que outros sistemas de automação e as emissoras já usam (guia §6.2) | Opus (melhor compressão, menos compatível com ferramentas antigas) |
| SHA-256 como hash de auditoria; MD5 só compat | Colisões de MD5 conhecidas; SHA-256 é o padrão atual (guia §6.3) | Só MD5 (herdado de sistemas antigos) |
| Relatório nasce do log, não da grade | A grade é o plano; o log é o que foi ao ar (guia §6.3) | Gerar o relatório a partir da grade (errado quando algo falha) |
| Sem edição da gravação no módulo | A gravação é prova (guia §6.5) | Editor de áudio embutido |
| Nomes de ficheiro na hora da emissora (-03:00, AU-A16) | O nome previsto é o nome real gravado; nunca UTC | Nomes em UTC (era o scaffold) |
| CSV gerado em Rust puro no lib.rs | Não precisa do core; RFC 4180 é trivial | Passar CSV pelo core (ainda não existe essa função no contrato) |
| PDF do comprovante adiado | Biblioteca e layout por decidir; CSV cobre o conteúdo | Inventar um PDF agora com layout improvisado |

---

## 6. CI (`.github/workflows/ci.yml`)

- Corre em `ubuntu-latest` **e** `windows-latest` a cada push/PR para `main`.
- Passos: dependências de sistema no Linux (WebKitGTK 4.1,
  AppIndicator, librsvg, patchelf, ALSA, FFmpeg) → Rust stable →
  `cargo test` → Node 20 → `npm ci` → `npm run build` (tsc + Vite) →
  `tauri build` (instaladores `.msi` / `.deb` / `.AppImage`).
- Usa a dependência **git** do `radio-core` (branch `main`).

---

## 7. TODOs abertos (ordem sugerida)

1. **Prompt 5 — captura real de áudio — feito.** A captura real
   existe (`captura.rs`): loopback/monitor no Linux e entrada nos
   dois sistemas; no Windows, a fonte "loopback" é recusada com erro
   explícito (DOC-C1) e o mix grava-se no Play It!. Guarda em
   runtime: a enumeração de dispositivos só corre quando o operador
   abre o seletor (AU-A14).
2. **Confirmar as assinaturas do `radio-core`** (§3.5) quando o core
   ficar estável; ajustar `lib.rs` + `api.ts` se divergirem.
3. **Ler o log real (`PlayLog`) — feito para a Linha do tempo
   (AU-M25).** Os Relatórios "a partir do log" leem o CSV do Play
   It!; as secções de demonstração usam `fixtures/log-exemplo.csv`.
4. **Exportação `.exp` em pausa** (decisão da emissora, 08/12/2026) —
   ver `docs/RELATORIOS.md` §2.4.
5. **Comprovante em PDF** (biblioteca + layout).
6. **Reprodutor com seek** na Linha do Tempo (abrir o ficheiro e
   saltar para o segundo).
7. **Hora local** nos nomes de ficheiro e nos timestamps (substituir o
   UTC do scaffold pelo relógio da emissora).
8. **Índice de gravações** (`gravacoes.json`/SQLite com SHA-256 no
   fecho) e **retenção automática** (apagar os mais antigos com aviso).
9. **Fingerprint acústico** (Chromaprint/AcoustID) — fase 2.

# Record It! — Gravação de censura/auditoria e relatórios de auditoria/comprovante

**Projeto:** Automação de Rádio (Play It! + Make It! + Record It!)
**Stack:** Tauri 2 + Rust (`radio-core`) + React 18 / TypeScript 5 / Vite 5
**Sistemas:** Windows 10/11 e Linux (Ubuntu/Debian primeiro)
**Rede:** 100% offline no runtime — nenhuma chamada de rede, nenhuma conta na nuvem.

> Este repositório segue o `guia-design-automacao-radio.md` (§§3, 6 e 11) do
> projeto. Em caso de conflito, o guia vence. As regras operacionais estão
> em `AGENTS.md` na raiz do projeto (`~/workspace/radio-automacao/`).

---

## 1. O que é

O **Record It!** é o módulo de **prova do que foi ao ar** da automação de
rádio. Ele faz duas coisas, e só duas:

1. **Grava o ar em contínuo** (gravação de censura/auditoria), em cortes
   de 15 minutos a 4 horas, dentro de `Gravacoes/YYYY-MM-DD/`.
2. **Emite os relatórios** que provam o que foi ao ar:
   - **Relatório de execução musical** em CSV (a exportação `.exp`
     do ECAD está **em pausa** por decisão da emissora, 08/12/2026 —
     ver `docs/RELATORIOS.md` §2.4);
   - **Comprovante de veiculação de spots** para o anunciante (`.csv`,
     PDF em fase posterior — ver `docs/RELATORIOS.md`);
   - **Log do dia / auditoria** em CSV e na linha do tempo interativa.

Outros sistemas de automação oferecem funções equivalentes — gravação
contínua de 24 h, linha do tempo, comprovantes e relatório de
execução musical em CSV.

### 1.1 Para que serve, na prática

- **Censura / auditoria:** se alguém questionar o que foi ao ar num
  certo dia e hora — um ouvinte, um anunciante, o ECAD, a Justiça — a
  emissora abre a gravação daquele minuto e ouve exatamente o que saiu.
- **ECAD:** a emissora tem de declarar as músicas que executou. O
  relatório nasce do **log de execução** (o que realmente tocou), não da
  grade planeada (o que devia tocar).
- **Comprovante de anunciante:** o cliente que pagou por 10 inserções
  recebe a prova de cada uma — data, hora, ficheiro de gravação e o
  segundo exato dentro do ficheiro, com o SHA-256 da gravação para ele
  verificar o ficheiro recebido.

### 1.2 O que o Record It! NÃO faz

- **Não toca rádio.** Isso é o Play It! (playout/automação).
- **Não monta grade nem mapa comercial.** Isso é o Make It! (opcional).
- **Não edita a gravação.** A gravação é prova: cortar, apagar ou
  reescrever um trecho é trabalho de outra ferramenta — dentro do
  Record It! não existe nenhum comando para isso, e nunca vai existir
  (guia §6.5).
- **Não faz financeiro** (faturamento, boletos, comissões) — fora do v1
  (guia §5.3).
- **Não depende de internet.** Nem para gravar, nem para gerar relatório.

---

## 2. As 3 camadas da prova

Nenhuma camada sozinha chega. O relatório cruza as três — e se uma
discordar, o relatório **assinala a divergência em vez de a esconder**
(guia §6.3):

| # | Camada | O que é | Onde vive |
|---|---|---|---|
| 1 | **Log de execução do Play It!** | Cada item tocado: início, fim, caminho do ficheiro, id interno, operador, origem (programado/manual/excluído). **É a fonte da verdade.** | `radio_core::play_log::PlayLog` (tabela `play_log` do SQLite) |
| 2 | **Cadastro (ID3 + hash)** | No cadastro de cada faixa guardam-se: os campos ID3 lidos então (título, artista, álbum, género, duração) **e** o SHA-256 (+ MD5 opcional) do ficheiro. | `radio_core::track::Track` (tabela `tracks` do SQLite) |
| 3 | **Gravação** | O áudio do ar, em cortes com timestamp, com o SHA-256 de cada ficheiro registado no fecho. | `Gravacoes/YYYY-MM-DD/*.mp3` (+ índice `gravacoes.json`/SQLite) |

### 2.1 Por que o hash, e por que dois hashes

- **SHA-256 — hash de auditoria.** É o padrão atual; forjar uma colisão
  intencional é impraticável. É o hash que prova integridade.
- **MD5 — só compatibilidade e deteção de duplicados.** Serve para
  comparar com sistemas antigos que já usam MD5. **Nunca usar MD5 como
  prova de integridade** — há colisões conhecidas e é barato forjá-lo.
  Se houver de se escolher um só, escolhe-se o SHA-256 (guia §6.3).

### 2.2 Os limites que o operador tem de conhecer

- **A ID3 pode estar errada, vazia ou mentir.** É metadado declarativo,
  escrito por quem etiquetou o ficheiro. Por isso se guarda uma cópia
  dos campos ID3 no momento do cadastro — o ficheiro pode ser
  retaggeado ou substituído depois, e o relatório usa o que estava
  cadastrado na altura em que tocou.
- **O hash identifica o ficheiro, não o áudio.** O mesmo spot
  re-exportado em MP3 com outro bitrate tem outro hash; o mesmo áudio
  com outra tag ID3 também. Por isso:
  - se o ficheiro mudar (hash diferente do cadastrado), o relatório
    marca `ficheiro alterado desde o cadastro` e mostra o hash antigo
    e o novo;
  - para identificar o áudio mesmo com re-encode, a solução correta é
    **fingerprint acústico (Chromaprint / AcoustID)** — fase 2, não MVP.
- **O relatório nasce do log, não da grade.** A grade diz o que devia
  tocar; o log diz o que tocou. Se um spot falhou (ficheiro em falta),
  ele aparece no log como não-veiculado — e não entra no relatório
  como veiculado.

---

## 3. Arquitetura

```text
┌─────────────────────────────────────────────────────────┐
│  UI — React/TS (este repo, src/)                        │  ← só desenha estado
│   PainelGravacao · LinhaDoTempo · Relatorios            │
├─────────────────────────────────────────────────────────┤
│  Tauri commands (IPC fino) — src-tauri/src/lib.rs       │  ← sem lógica de rádio
│   calcular_hash · listar_gravacoes
│   iniciar_gravacao · parar_gravacao · ...               │
├─────────────────────────────────────────────────────────┤
│  radio-core (Rust puro, sem Tauri, sem SO)              │
│   play_log · track (ID3 + hash) · ecad (CSV; .exp em pausa) · recorder│
├─────────────────────────────────────────────────────────┤
│  Adaptadores de plataforma (AudioSink / AudioSource)    │
│   Windows: entrada (loopback indisponível — o cpal não   │
│   expõe o WASAPI loopback) · Linux: PipeWire/PulseAudio  │
└─────────────────────────────────────────────────────────┘
  Disco: SQLite (índice) + pastas de áudio (verdade) + .txt (mapas/grades)
```

Regras (guia §3.2, `AGENTS.md` §3):

1. O `radio-core` nunca importa Tauri nem chama API de SO diretamente —
   tudo passa por um `trait` (`AudioSink`, `Clock`, `FileStore`).
2. O callback de áudio só drena um ring buffer. Decodificação corre
   noutra thread.
3. Um único caminho canónico por ação — UI, botoneira, mapa e rede
   chamam o mesmo comando.
4. Estado persistido em SQLite + ficheiros `.txt`/`.json` legíveis por
   humanos. Nunca um formato binário proprietário como única fonte.

Detalhe completo em [`docs/ARQUITETURA.md`](docs/ARQUITETURA.md).

### 3.1 Dependência do radio-core

O `radio-core` é uma crate à parte, construída em paralelo, e vive no
seu próprio repositório. O `src-tauri/Cargo.toml` usa a dependência por
**git**:

```toml
radio-core = { git = "https://github.com/therobertojr/radio-core", branch = "main" }
```

**Alternativa local (recomendada durante o desenvolvimento):** quando
os 4 repositórios estiverem lado a lado em
`~/workspace/radio-automacao/repos/` (isto é, `radio-core/`,
`play-it/`, `make-it/` e `record-it/` na mesma pasta), pode trocar-se
a linha por dependência por **path**, para trabalhar no core sem fazer
push a cada teste:

```toml
radio-core = { path = "../radio-core" }
```

Depois de trocar, correr `cargo test --manifest-path src-tauri/Cargo.toml`
para o Cargo resolver a dependência local. **Não commitar as duas
formas ao mesmo tempo** — o `Cargo.toml` fica com uma só (git, por
defeito; path só no trabalho local).

O contrato exato com o core — nomes de tipos e funções, sem inventar
outra API — está documentado no cabeçalho de
`src-tauri/src/lib.rs` e em `docs/ARQUITETURA.md`.

---

## 4. Mapa de pastas

```text
record-it/
  README.md                  ← este ficheiro
  LICENSE                    ← MIT
  .gitignore
  package.json               ← React 18, TS 5, Vite 5, Tauri CLI/API 2
  vite.config.ts             ← Vite (porta 1420, padrão Tauri 2)
  tsconfig.json / tsconfig.node.json
  index.html
  src/
    main.tsx                 ← entrada React
    App.tsx                  ← 3 abas: Gravação | Linha do tempo | Relatórios
    styles.css               ← tema claro por omissão (Material Design 3),
                               personalizável; ver docs/TEMA.md
    lib/
      api.ts                 ← invoke() aos comandos Tauri + tipos do contrato
      tema.ts                ← papéis Material (Claro/Escuro/Estúdio/
                               Alto contraste/Personalizado) + persistência
                               em localStorage (migra o formato anterior)
    components/
      PainelGravacao.tsx     ← fonte, formato, bitrate, corte, retenção, REC
      LinhaDoTempo.tsx       ← linha do tempo por hora + salto para o segundo
      Relatorios.tsx         ← CSV de auditoria/comprovante (ECAD .exp em pausa), SHA-256+MD5
      SeletorTema.tsx        ← seletor de tema + editor de papéis Material
      Icone.tsx              ← ícones estilo Material Symbols/Icons (SVG)
  src-tauri/
    Cargo.toml               ← tauri 2, serde, radio-core (git)
    tauri.conf.json          ← identifier com.therobertojr.recordit; .msi + .deb
    build.rs                 ← tauri_build::build()
    capabilities/
      default.json           ← permissões Tauri 2 (só core:default)
    icons/                   ← icon.png, 128x128, 32x32, icon.ico
    src/
      main.rs                ← binário: chama record_it_lib::run()
      lib.rs                 ← comandos Tauri FINOS + estado da sessão + testes
  fixtures/
    log-exemplo.csv          ← log de execução de exemplo (5 linhas; SHA-256 fictícios)
    gravacoes/
      README.md              ← onde ficam as gravações reais (NÃO commitadas)
  docs/
    INSTALACAO.md            ← pré-requisitos e instalação passo a passo
    EXECUCAO.md              ← dev, produção, instalador, primeiro uso, problemas
    ARQUITETURA.md           ← camadas, comandos, estado, decisões
    RELATORIOS.md            ← CSV de auditoria, comprovante, hashes, limites (.exp em pausa)
    TEMA.md                  ← Material Design 3: papéis de cor, temas,
                               tipografia, formas, componentes, ícones
  .github/
    workflows/
      ci.yml                 ← ubuntu-latest + windows-latest
```

---

## 5. Começar depressa

```bash
# 1. Pré-requisitos: Rust (rustup), Node 20+, Git, FFmpeg
#    e, no Linux, as dependências do Tauri — ver docs/INSTALACAO.md
# 2. Clonar os 4 repos lado a lado (ver docs/INSTALACAO.md §4)
# 3. Entrar neste repo e instalar:
npm ci
npm run dev          # abre o Record It! em modo desenvolvimento
```

- Instalação completa, passo a passo: [`docs/INSTALACAO.md`](docs/INSTALACAO.md)
- Rodar, gerar instalador, primeiro uso e problemas comuns:
  [`docs/EXECUCAO.md`](docs/EXECUCAO.md)
- Relatórios (ECAD, comprovante, hashes): [`docs/RELATORIOS.md`](docs/RELATORIOS.md)

---

## 6. Estado atual (08/12/2026)

A aplicação abre, as três telas funcionam, os comandos Tauri delegam
no `radio-core` e o CI (Windows + Linux) está verde. O que ficou
como esqueleto / TODO está abaixo — nada disto foi escondido.

**O que já funciona:**

- UI completa (3 abas) em tema claro por omissão (personalizável no
  cabeçalho: Claro, Escuro, Estúdio, Alto contraste ou papéis
  Material próprios, guardados em `localStorage` — ver
  `src/lib/tema.ts` e `docs/TEMA.md`), com os controlos do guia §6.2
  (fonte, formato, bitrate 32–320 kbps, corte 15 min–4 h, pasta,
  retenção) e tempo decorrido a contar. O visual segue o Material
  Design 3 (papéis de cor, escala tipográfica, formas, componentes —
  botões filled/tonal/outlined/text, chips tonais, cartões com
  elevação suave, interruptor, deslizador, abas) sobre a lógica de
  playout do estudo visual (§3): superfícies claras, divisores de
  1 px, densidade compacta, sem gradientes nem "cara de IA".
- Linha do tempo por hora com os itens do log de exemplo; clicar num
  item regista o salto para o segundo exato.
- Relatórios de auditoria e comprovante de anunciante em CSV (a
  exportação `.exp` do ECAD está em pausa por decisão da emissora,
  08/12/2026), com descarga de ficheiro; cálculo de SHA-256 + MD5
  de qualquer ficheiro via `radio_core::track::hash_file`.
- Comandos Tauri finos em `src-tauri/src/lib.rs`, com testes unitários
  das funções puras (`cargo test`).
- CI (GitHub Actions) para Windows e Linux.

**O que ficou como esqueleto / TODO (não confundir com pronto):**

1. **Captura de áudio real (Prompt 5 do guia) — implementada.**
   `iniciar_gravacao` / `parar_gravacao` gravam de facto (ver
   `docs/EXECUCAO.md` §4): no Linux, o monitor PipeWire/PulseAudio;
   no Windows, a fonte "loopback" é recusada com erro explícito
   (DOC-C1 — o cpal não expõe o loopback WASAPI): aí, grave o mix
   no Play It!. O ficheiro de prova é WAV com SHA-256 no fecho; o
   formato de entrega é uma conversão do WAV via ffmpeg. A
   enumeração de dispositivos só corre quando o operador abre o
   seletor (AU-A14) — a app nunca toca no áudio ao arrancar.
2. **Exportação `.exp` do ECAD — em pausa por decisão da emissora
   (08/12/2026).** O relatório de auditoria é o CSV simples. O
   comando valida com `validate_ecad_record` e gera com `to_exp_line`
   do `radio-core`, mas o layout real ainda precisa de ser confirmado
   com o ECAD (ou com um `.exp` real da emissora) e a UI não oferece
   o botão. Não foi inventado nenhum layout definitivo. Ver
   `docs/RELATORIOS.md` §2.4.
3. **Leitura do log real — implementada.** A Linha do tempo lê o
   `PlayLog` do `radio-core` (log de execução do Play It!, AU-M25)
   e os Relatórios "a partir do log" leem o CSV colado; as secções
   de demonstração continuam a usar os dados de exemplo de
   `fixtures/log-exemplo.csv`.
4. **Comprovante em PDF.** O conteúdo completo já existe em CSV; falta
   decidir a biblioteca e o layout do PDF.
5. **Reprodutor com seek na Linha do Tempo — implementado
   (AU-M25).** Clicar num item que foi ao ar encontra o ficheiro de
   gravação que cobre esse instante e reproduz-o com o mesmo
   reprodutor da aba Arquivo, com seek para o segundo exato.
6. **Hora local nos nomes de ficheiro — implementada (AU-A16).**
   Os nomes usam a hora da emissora (-03:00): o nome previsto na
   tela é o nome real gravado (`2026-12-08_06-00-00_loopback.wav`).
7. **Fingerprint acústico (Chromaprint/AcoustID)** — fase 2, não MVP.

Ver a lista completa de TODOs em `docs/ARQUITETURA.md` (§7) e no
relatório de entrega deste scaffold.

---

## 7. Licença

MIT — ver [`LICENSE`](LICENSE).

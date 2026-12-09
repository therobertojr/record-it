# Execução — Record It!

> Como rodar em desenvolvimento e em produção, como gerar o
> instalador, o primeiro uso passo a passo e a solução de problemas
> comuns. Pré-requisitos: `docs/INSTALACAO.md`.

---

## 1. Rodar em desenvolvimento

```bash
cd ~/workspace/radio-automacao/repos/record-it
npm run dev
```

O `npm run dev` corre `tauri dev`: compila o backend Rust, arranca o
Vite na porta **1420** e abre a janela do Record It! com
*hot-reload* — cada alteração no `src/` (React) ou no `src-tauri/src/`
(Rust) recarrega a aplicação. Para mexer só no frontend sem o Tauri
(útil para ajustar CSS/layout):

```bash
npm run dev:web     # só o Vite, em http://localhost:1420
```

> Atenção: no modo `dev:web` (só navegador) os botões que chamam
> comandos Tauri (`invoke`) falham — não há backend Tauri a responder.
> É normal: os comandos só existem dentro da janela Tauri (`npm run dev`).

Outros comandos:

| Comando | O que faz |
|---|---|
| `npm run build` | `tsc` (verificação de tipos) + `vite build` (frontend para `dist/`) |
| `npm run preview` | Serve o `dist/` construído, para conferir o build |
| `npm run tauri` | Atalho para o CLI do Tauri (`npx tauri …`) |
| `cargo test --manifest-path src-tauri/Cargo.toml` | Testes Rust dos comandos Tauri |

---

## 2. Rodar em produção (aplicação instalada)

Depois de gerar o instalador (§3) e instalá-lo, o Record It! abre
como qualquer aplicação: no Windows, pelo menu Iniciar ("Record It!");
no Linux, pelo lançador de aplicações ou pelo comando `record-it`
(se instalado via `.deb`) / correndo o `.AppImage`.

A aplicação é **offline**: não precisa de internet para gravar nem
para gerar relatórios. Os ficheiros ficam no disco local:

- Gravações: `<pasta configurada>/Gravacoes/YYYY-MM-DD/` (por defeito,
  a pasta é `Gravacoes`, relativa à pasta de trabalho da emissora).
- Relatórios gerados: descarregados pelo operador para onde ele
  escolher (o botão "Descarregar" guarda o `.csv`).

---

## 3. Gerar o instalador

```bash
cd ~/workspace/radio-automacao/repos/record-it
npm run build
npm run tauri build
```

O `tauri build` compila em modo release e empacota:

| SO | Instalador gerado | Onde fica |
|---|---|---|
| Windows | `.msi` (e `.exe` NSIS, se configurado) | `src-tauri/target/release/bundle/msi/` |
| Linux | `.deb` e `.AppImage` | `src-tauri/target/release/bundle/deb/` e `.../appimage/` |

O `tauri.conf.json` já define `bundle.targets: ["msi", "deb",
"appimage"]` e o identificador `com.therobertojr.recordit`.

> **Ícones:** o bundle precisa dos ícones em `src-tauri/icons/`
> (`icon.png`, `128x128.png`, `32x32.png`, `icon.ico`) — já incluídos
> neste scaffold (círculo REC vermelho sobre fundo escuro). Para
> trocar o ícone, gere os ficheiros com
> `npm run tauri icon caminho/para/logo.png` (o CLI gera todos os
> tamanhos) e volte a correr o build.

---

## 4. Primeiro uso — configurar, gravar, gerar relatório

### 4.1 Configurar qualidade, corte, pasta e retenção

1. Abra o Record It! e fique na aba **Gravação**.
2. Escolha a **fonte**:
   - **Loopback do sistema** (só no Linux): grava o que saiu para a
     placa de som (monitor PipeWire/PulseAudio) — é a fonte de prova.
     No Windows, o loopback WASAPI não é exposto pelo cpal e a fonte
     é recusada com erro explícito (DOC-C1): aí, grave o mix no
     Play It! (botão "Gravar mix").
   - **Entrada de áudio**: microfone / linha (nos dois sistemas).
   - **Mix interno** e **Ambas**: recusadas no Record It! — o mix
     interno grava-se no Play It! (`motor_gravar_mix`).
3. Escolha o **formato** (MP3 por defeito — é o que outros sistemas de
   automação e as emissoras já usam) e o **bitrate** (32 a 320 kbps; 128 kbps é um bom
   ponto de partida para voz/música em censura). Os bitrates **64, 128 e 320 kbps**
   aparecem assinalados como recomendados. **Quanto maior a qualidade, maiores os
   ficheiros** — a UI mostra a estimativa ao lado da escolha (cálculo:
   bitrate × 3600 s / 8): 64 kbps ≈ 28,8 MB/hora, 128 kbps ≈ 57,6 MB/hora
   (≈ 1,38 GB/dia), 320 kbps ≈ 144 MB/hora. Atenção: o ficheiro de prova é
   sempre WAV (≈ 635 MB/hora), por isso o consumo real em disco é a soma da
   prova WAV com o ficheiro de entrega.
4. Escolha o **corte**: a cada 1 min, 5 min, 15 min, 30 min, 1 h, 2 h, 4 h,
   8 h, 12 h ou 24 h. O ficheiro novo começa sem perder áudio na transição
   (cada corte fecha o segmento com SHA-256 e abre o seguinte). Para
   auditoria diária, 1 h é o valor habitual; cortes de 1 ou 5 minutos só
   fazem sentido para testes ou para isolar trechos curtos — geram muitos
   ficheiros.
5. Confirme a **pasta base** (`Gravacoes`) e a **retenção** (90 dias por
   defeito). A UI mostra o espaço livre no disco e o consumo estimado por
   dia ao bitrate escolhido. A pasta é criada se não existir; se não for
   possível criá-la, a gravação não arranca e o erro é mostrado.

> **Limpeza automática:** ao iniciar a gravação, o Record It! apaga os
> ficheiros de gravação mais antigos que a retenção (nunca o segmento em
> gravação) e indica quantos ficheiros e quantos MB foram removidos. O
> botão **"Limpar gravações antigas agora"** corre a mesma limpeza a
> pedido, com confirmação. A limpeza apaga ficheiros inteiros — nunca
> edita uma gravação por dentro. A retenção mínima é 1 dia.
>
> **Compactação da base de dados:** o índice das gravações é uma base
> SQLite (`<pasta>/radio.db`, tabela `segmentos`: ficheiro, início, fim,
> formato, bitrate, SHA-256, tamanho). O botão **"Compactar base de
> dados"** corre `VACUUM` + `ANALYZE` e mostra o tamanho antes e depois.
> A base é (re)indexada sempre que uma gravação para e antes de cada
> compactação. O índice usa o `rusqlite` embutido (SQLite na própria
> app, decisão D3 — já feita): não é preciso instalar o executável
> `sqlite3`. O `ffmpeg` da conversão é o binário estático embutido no
> pacote (decisão D3).

> **Captura real:** a captura de áudio já existe (ver `captura.rs`):
> a thread de captura lê o dispositivo de entrada (no Linux, o
> monitor PipeWire/PulseAudio; no Windows, a fonte "loopback" é
> recusada com erro explícito porque o cpal não expõe o loopback
> WASAPI — aí, grave o mix no Play It!). O ficheiro de
> prova é WAV com SHA-256 no fecho; o formato de entrega é uma
> conversão do WAV via ffmpeg.

### 4.2 Iniciar e parar a gravação

1. Com a configuração pronta, clique em **"● Iniciar gravação"**.
2. O estado muda para **GRAVANDO** e o tempo decorrido começa a
   contar. O nome do ficheiro atual aparece por baixo
   (`Gravacoes/2026-12-08/2026-12-08_06-00-00_loopback.wav`).
3. Para parar, clique em **"■ Parar gravação"**. O resumo da sessão
   aparece no painel — o ficheiro é fechado e o seu SHA-256 é
   registado no índice de gravações.

Enquanto grava, **não é possível mudar a configuração** (os campos
ficam desativados) — para mudar o formato ou o corte, pare primeiro,
mude e volte a iniciar.

### 4.3 Gerar o relatório de auditoria (CSV)

1. Vá à aba **Relatórios**.
2. Cole o CSV do log de execução do Play It! (comando
   `motor_log_csv`) no campo "Log de execução".
3. Clique em **"Auditoria por ficheiro (CSV)"**. O conteúdo gerado
   aparece no painel: uma linha por ficheiro que foi ao ar, com
   nome do ficheiro, título/artista (ID3 do cadastro), código,
   número de veiculações, primeira e última veiculação e a lista de
   horários.
4. Clique em **"Descarregar .csv"** para guardar o ficheiro
   (`relatorio-auditoria.csv`) e abrir na planilha.

Os relatórios por execução (uma linha por veiculação) estão nos
botões **"Músicas (CSV)"**, **"Spots (comprovante, CSV)"** e
**"Músicas por execução (CSV)"** da mesma aba.

> A exportação `.exp` está em pausa por decisão da emissora
> (08/12/2026): o relatório de auditoria é o CSV simples. Ver
> `docs/RELATORIOS.md` §2.4.

### 4.4 Gerar o comprovante de anunciante

1. Na aba **Relatórios**, secção "Veiculação de spots", clique em
   **"Gerar comprovante (CSV)"**.
2. O CSV traz, por veiculação: cliente, spot (código + título),
   data/hora, duração, ficheiro de gravação, timestamp dentro do
   ficheiro e SHA-256 da gravação.
3. Clique em **"Descarregar comprovante .csv"** e envie ao anunciante
   junto com o ficheiro de gravação — ele pode verificar o ficheiro
   com o SHA-256 incluído.

O comprovante em **PDF** ainda está por fazer (o CSV já tem o conteúdo
completo) — ver `docs/RELATORIOS.md` §3.

### 4.5 Consultar a linha do tempo e o arquivo de gravações

1. Vá à aba **Linha do tempo**.
2. O gráfico mostra os itens do log por hora (0h–23h). As horas sem
   registo aparecem como "sem registo".
3. Clique num item da tabela do log para saltar para o segundo exato
   dentro do ficheiro de gravação. O salto fica registado no painel
   (ficheiro + `HH:MM:SS` + segundo do dia).

> **Estado atual:** a Linha do tempo lê o log de execução real do
> Play It! (AU-M25): o operador escolhe o CSV do log e a pasta base
> das gravações; clicar num item que foi ao ar reproduz a prova
> nesse segundo exato, com o mesmo reprodutor da aba **Arquivo**.

4. Vá à aba **Arquivo** para pesquisar as gravações reais: escolha a
   pasta base, filtre por data (`AAAA-MM-DD`) e por hora inicial/final
   e/ou por nome, e clique em **"Listar gravações"**. Clique em
   **"Ouvir"** num ficheiro para o reproduzir no leitor embutido e use
   **"Saltar para a hora"** (`HH:MM:SS`) para ouvir a partir de um
   timestamp exato dentro do ficheiro. **"Exportar lista (CSV)"**
   descarrega a lista filtrada (nome, caminho, início, tamanho,
   modificado). Ouvir nunca altera a gravação.

### 4.6 Retenção e disco cheio

- **Retenção:** as gravações mais antigas do que N dias (configurado
  no painel, mínimo 1 dia) são apagadas automaticamente ao iniciar a
  gravação — nunca o segmento em gravação. O botão **"Limpar
  gravações antigas agora"** corre a mesma limpeza a pedido, com
  confirmação, e indica quantos ficheiros e quantos MB foram removidos.
- **Disco cheio:** a regra é **alertar e parar a gravação nova, nunca
  apagar prova sem confirmação do administrador** (guia §6.2). Se o
  disco encher, pare a gravação, liberte espaço (ou mova as gravações
  antigas para arquivo externo) e volte a iniciar.
- **Backup:** copie a pasta `Gravacoes/` (e o `radio.db`) para outro
  disco com regularidade. A gravação é prova — sem backup, não há
  prova depois de uma falha de disco.

---

## 5. Testar sem ir ao ar

Para testar os relatórios sem uma emissora no ar:

1. **Relatórios:** use os dados de exemplo — os botões da aba
   Relatórios já geram CSV a partir de
   `fixtures/log-exemplo.csv` (os mesmos dados que a UI mostra).
2. **Hash:** na aba Relatórios, secção "Auditoria de ficheiro", ponha
   o caminho de qualquer ficheiro e clique em "Calcular SHA-256 +
   MD5". Compare com `sha256sum ficheiro` (Linux) ou
   `Get-FileHash ficheiro -Algorithm SHA256` (PowerShell).
3. **Áudio de teste:** gere um tom de teste com o FFmpeg (sem precisar
   de placa de som):
   ```bash
   ffmpeg -f lavfi -i "sine=frequency=440:duration=60" -b:a 128k teste-60s.mp3
   ```
   Use-o para testar a listagem de gravações e o cálculo de hash.
4. **Testes automatizados:** `cargo test --manifest-path src-tauri/Cargo.toml`
   (Rust) e `npm run build` (verificação de tipos + build do frontend).

---

## 6. Solução de problemas comuns

### 6.1 `npm run dev` falha com erro de WebKitGTK / `webkit2gtk` (Linux)

Faltam as dependências de sistema do Tauri. Instale (ver
`docs/INSTALACAO.md` §3.2):

```bash
sudo apt-get update
sudo apt-get install -y libwebkit2gtk-4.1-dev libappindicator3-dev librsvg2-dev patchelf libasound2-dev
```

### 6.2 `cargo` não é encontrado

O Rust não está no `PATH` desta sessão do terminal. Feche e reabra o
terminal, ou corra `source "$HOME/.cargo/env"` (Linux) — ver
`docs/INSTALACAO.md` §2.3/§3.3.

### 6.3 `npm ci` falha / `node --version` mostra uma versão antiga

O Node tem de ser **20+**. No Linux, instale pelo NodeSource (ver
`docs/INSTALACAO.md` §3.1). No Windows, instale o LTS em
<https://nodejs.org> e reabra o terminal.

### 6.4 Os botões de relatório dão erro no navegador (`npm run dev:web`)

Normal: no modo só-Vite não há backend Tauri. Use `npm run dev`
(janela Tauri) para os comandos funcionarem.

### 6.5 "Já existe uma gravação em curso"

O `iniciar_gravacao` recusa iniciar uma segunda sessão enquanto a
primeira não for parada. Clique em "■ Parar gravação" e volte a
iniciar. Se a aplicação fechou com uma sessão por parar, reinicie a
aplicação — a sessão vive só em memória e não sobrevive ao fecho.

### 6.6 "Não foi possível calcular o hash"

O caminho não existe ou a aplicação não tem permissão de leitura.
Confirme o caminho (a pasta `Gravacoes/` é relativa à pasta de
trabalho da emissora) e as permissões do ficheiro.

### 6.7 O relatório de auditoria sai vazio ou incompleto

Causas habituais: o CSV do log colado está vazio, as entradas não
têm `aired=true` (nada foi mesmo ao ar no período), ou os ficheiros
não estão cadastrados — nesse caso as linhas aparecem com o nome do
ficheiro vazio e o título/artista do log. Complete o cadastro
(ID3 + hash) no Play It! / Make It! e volte a gerar.

### 6.8 A gravação não aparece na Linha do tempo

No scaffold, a Linha do tempo mostra os dados de exemplo, não as
gravações do disco. Para ver os ficheiros que existem, use o comando
`listar_gravacoes` (a UI de listagem de ficheiros é trabalho do v1).
Confirme que os ficheiros estão em `Gravacoes/YYYY-MM-DD/` com o nome
`YYYY-MM-DD_HH-MM-SS_fonte.mp3`.

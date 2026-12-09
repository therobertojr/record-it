# Instalação — Record It!

> Guia passo a passo, com os comandos exatos, para Windows 10/11 e
> Linux (Ubuntu/Debian). Tudo o que é preciso instalar antes de correr
> o Record It! pela primeira vez. Se já tem o Play It! instalado, a
> maior parte disto já está feita — confirme só a secção 5 (FFmpeg).

---

## 1. O que vai ser instalado

| Ferramenta | Para quê | Versão mínima |
|---|---|---|
| **Rust** (via rustup) | Compilar o `radio-core` e o backend Tauri | stable mais recente (edition 2021, rust 1.77+) |
| **Node.js** | Frontend React/TypeScript/Vite | **Node 20+** (LTS) |
| **Git** | Clonar os repositórios | qualquer versão recente |
| **FFmpeg** | Decoders de áudio (Opus do WhatsApp, WMA) e áudio de teste | qualquer versão recente (só decoders; builds estáticos GPLv3) |
| **Dependências do Tauri (Linux)** | WebView (WebKitGTK), indicadores de sistema, etc. | ver §3.2 |
| **WebView2 (Windows)** | WebView do Tauri no Windows | já vem no Windows 11; no Windows 10 instalar se pedir |

Nada disto precisa de internet **depois de instalado**: o runtime do
Record It! é 100% offline. A internet só é precisa na instalação (para
descarregar as ferramentas e as dependências) e para o `git clone`.

---

## 2. Windows 10/11

### 2.1 Git

1. Descarregue o Git em <https://git-scm.com/download/win> e instale
   com as opções predefinidas.
2. Confirme no **PowerShell**:
   ```powershell
   git --version
   ```

### 2.2 Node.js 20+ (LTS)

1. Descarregue o instalador LTS em <https://nodejs.org> (versão 20 ou
   superior) e instale com as opções predefinidas. O instalador inclui
   o `npm`.
2. Confirme no **PowerShell** (feche e reabra o terminal depois de
   instalar):
   ```powershell
   node --version   # tem de mostrar v20.x (ou superior)
   npm --version
   ```

### 2.3 Rust (via rustup)

1. Descarregue o `rustup-init.exe` em <https://rustup.rs> e corra-o.
2. Escolha a instalação predefinida (opção `1` — "Proceed with standard
   installation"). O rustup instala o `cargo`, o `rustc` e o toolchain
   stable.
3. Feche e reabra o PowerShell e confirme:
   ```powershell
   cargo --version
   rustc --version
   ```
4. Instale o target de MSVC se o rustup perguntar: no Windows, o Rust
   precisa das **Build Tools do Visual Studio** (C++). Se o `cargo`
   reclamar de `link.exe` em falta, instale as Build Tools em
   <https://visualstudio.microsoft.com/visual-cpp-build-tools/> e
   marque **"Desenvolvimento para desktop com C++"**.

### 2.4 FFmpeg (Windows)

1. Descarregue uma build estática em <https://www.gyan.dev/ffmpeg/builds/>
   (ficheiro `ffmpeg-release-essentials.zip`).
2. Descompacte para `C:\ffmpeg` (fica `C:\ffmpeg\bin\ffmpeg.exe`).
3. Adicione `C:\ffmpeg\bin` ao `PATH` (Pesquisar → "Editar as variáveis
   de ambiente do sistema" → Variáveis de Ambiente → Path → Novo).
4. Confirme num PowerShell novo:
   ```powershell
   ffmpeg -version
   ```

### 2.5 WebView2 (Windows 10)

O Windows 11 já traz o WebView2. O instalador `.msi` do Record It!
traz o bootstrapper do WebView2 embutido (`webviewInstallMode:
embedBootstrapper`): se o runtime não estiver instalado, o instalador
descarrega-o da Microsoft nessa altura — é preciso internet nesse
momento. Num PC sem internet e sem WebView2, instale antes o runtime
"Evergreen" a partir de outro PC, em
<https://developer.microsoft.com/microsoft-edge/webview2/>.

---

## 3. Linux (Ubuntu / Debian)

Testado no Ubuntu 22.04/24.04. Outras distribuições Debian-based
seguem os mesmos pacotes (nomes podem variar).

### 3.1 Git, Node.js 20+ e ferramentas de build

```bash
sudo apt-get update
sudo apt-get install -y git curl build-essential
```

**Node.js 20+** — o Node dos repositórios do Ubuntu pode ser antigo.
Instale pelo NodeSource (LTS 20):

```bash
curl -fsSL https://deb.nodesource.com/setup_20.x | sudo -E bash -
sudo apt-get install -y nodejs
node --version   # tem de mostrar v20.x (ou superior)
npm --version
```

### 3.2 Dependências do Tauri 2 (obrigatórias)

O Tauri 2 usa o WebView nativo do sistema (WebKitGTK) e precisa destas
bibliotecas de desenvolvimento — sem elas o `cargo test` / `npm run dev`
falha com erros de `webkit2gtk` ou `libappindicator`:

```bash
sudo apt-get install -y \
  libwebkit2gtk-4.1-dev \
  libappindicator3-dev \
  librsvg2-dev \
  patchelf \
  libasound2-dev
```

> Nota: o `libwebkit2gtk-4.1-dev` é o pacote do Tauri 2. O pacote
> antigo `libwebkit2gtk-4.0-dev` (Tauri 1) **não** serve. Se o `apt`
> disser que o pacote não existe, faça `sudo apt-get update` primeiro
> e confirme a versão do Ubuntu (22.04+).

### 3.3 Rust (via rustup)

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

Escolha a instalação predefinida (opção `1`). Depois feche e reabra o
terminal (ou corra `source "$HOME/.cargo/env"`) e confirme:

```bash
cargo --version
rustc --version
```

### 3.4 FFmpeg

```bash
sudo apt-get install -y ffmpeg
ffmpeg -version
```

O FFmpeg é usado pelo `radio-core` como fallback de decodificação
(Opus do WhatsApp e WMA — o Symphonia não cobre bem esses dois, guia
§11.2) e para gerar áudio de teste. Só são usados decoders de áudio;
os builds estáticos embutidos no pacote são **GPLv3** (não LGPL) —
ver `THIRD-PARTY-LICENSES.md`.

---

## 4. Clonar os 4 repositórios lado a lado

Os 4 repositórios do projeto vivem **lado a lado** na mesma pasta,
para a dependência local por path funcionar (ver README.md §3.1):

```bash
mkdir -p ~/workspace/radio-automacao/repos
cd ~/workspace/radio-automacao/repos
git clone https://github.com/therobertojr/radio-core.git
git clone https://github.com/therobertojr/play-it.git
git clone https://github.com/therobertojr/make-it.git
git clone https://github.com/therobertojr/record-it.git
```

> Os 4 repositórios existem e são públicos no GitHub desde
> 08/12/2026 — o `git clone` acima funciona. Se falhar, confirme o
> URL e a rede. O Record It! compila com a dependência por **git**
> (`branch = "main"`) ou por **path** (`path = "../radio-core"`) —
> ver README.md §3.1.

Estrutura final esperada:

```text
~/workspace/radio-automacao/repos/
  radio-core/
  play-it/
  make-it/
  record-it/     ← este repositório
```

---

## 5. Instalar as dependências do Record It!

```bash
cd ~/workspace/radio-automacao/repos/record-it
npm ci
```

O `npm ci` instala as dependências exatas do `package-lock.json`
(React 18, TypeScript 5, Vite 5, `@tauri-apps/cli` e
`@tauri-apps/api` v2). Na primeira vez também descarrega as
dependências Rust do `src-tauri/Cargo.toml` (Tauri 2, serde e o
`radio-core`) quando correr o primeiro `cargo test` ou `npm run dev`
— deixe o comando terminar; pode demorar vários minutos na primeira
vez.

Confirmar que está tudo certo:

```bash
npm run build        # tsc + Vite — tem de terminar sem erros
cargo test --manifest-path src-tauri/Cargo.toml
```

Se algum destes falhar, veja `docs/EXECUCAO.md` §6 (solução de
problemas comuns) antes de reinstalar tudo.

---

## 6. Atualizar depois

```bash
cd ~/workspace/radio-automacao/repos/record-it
git pull
npm ci
cargo test --manifest-path src-tauri/Cargo.toml
```

Se o `radio-core` mudar (nova API de relatórios), o `cargo`
descarrega a nova versão no próximo build — e os testes do
`src-tauri/src/lib.rs` acusam logo qualquer divergência de assinatura.

---

## 8. Instalador unificado da suíte (para os colegas da emissora)

Este guia acima é para instalar a partir do código (desenvolvimento).
Para **usar** o programa, não é preciso compilar nada: há instaladores
prontos na aba **Releases** do GitHub.

- **Instalar os 3 programas de uma só vez:** descarregue
  `AutomacaoRadio-0.1.0-Windows-x64.exe` (Windows) ou
  `automacao-radio-0.1.0-linux.tar.gz` (Linux) na Release da suíte, em
  https://github.com/therobertojr/play-it/releases — guia completo em
  `instalador/README.md` no repositório do Play It!.
- **Instalar só o Record It!:** o `.msi` (Windows) ou o `.deb` (Linux)
  desta app, na Release do repositório do Record It!.

O instalador unificado não é assinado por certificado de código: no
Windows aparece o aviso do SmartScreen ("editor desconhecido") — é
esperado; clique em "Mais informações" e depois em "Executar mesmo
assim".

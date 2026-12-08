# Tema — Material Design 3 no Record It!

**Referência de design da suíte:** Material Design 3 (Material You,
do Google) — para ícones, cores, tipografia, formas e componentes.
Diretrizes seguidas:

- Papéis de cor e esquemas: <https://m3.material.io/styles/color/roles>
  e <https://m3.material.io/styles/color/schemes>
- Escala tipográfica: <https://m3.material.io/styles/typography/type-scale>
- Forma: <https://m3.material.io/styles/shape/shape-scale>
- Elevação: <https://m3.material.io/styles/elevation>
- Ícones (Material Symbols/Icons): <https://m3.material.io/styles/icons>
  e <https://fonts.google.com/icons>
- Componentes: botões <https://m3.material.io/components/button>,
  chips <https://m3.material.io/components/chips>,
  cartões <https://m3.material.io/components/cards>,
  interruptor <https://m3.material.io/components/switch>,
  deslizador <https://m3.material.io/components/slider>,
  abas <https://m3.material.io/components/tabs>

Por cima do Material aplica-se a lógica de playout do estudo visual
do projeto (`research_notes/visuais-automacao-radio-20261208-2015/
report.md` §3): superfícies claras, divisores de 1 px, elevação em
vez de bordas grossas, densidade compacta mas legível, sem gradientes
chamativos nem "cara de IA". O Material dá a estrutura; o estudo dá
os valores e as restrições de rádio (ex.: o vermelho é estado — "no
ar"/REC e erro — nunca marca; o tema claro é o padrão).

---

## 1. Papéis de cor (tokens)

Todas as cores são **papéis Material**, não cores avulsas. Os papéis
vivem em `src/lib/tema.ts` (`CoresTema`) e chegam ao CSS como
variáveis `--md-*` em `:root` (ver `src/styles.css`).

| Papel | Uso no Record It! |
|---|---|
| `primary` / `on-primary` | Botões preenchidos, seleção, foco, links |
| `primary-container` / `on-primary-container` | Fundos suaves com a cor principal (ex.: hover de botão de texto) |
| `secondary` / `on-secondary` | Cor secundária (botões tonais) |
| `secondary-container` / `on-secondary-container` | Botões tonais |
| `tertiary` / `on-tertiary` | Aviso (âmbar) e terceiro acento |
| `tertiary-container` / `on-tertiary-container` | Faixa de aviso |
| `error` / `on-error` | **Estado "no ar" (REC) e erro — sempre vermelho** |
| `error-container` / `on-error-container` | Fundos de erro suaves |
| `surface` | Painéis e cartões |
| `surface-container` | Fundo da aplicação |
| `surface-container-low` / `-high` / `-highest` | Níveis de elevação tonal (fundos intermédios) |
| `surface-variant` | Superfície de variante (campos, fundos secundários) |
| `on-surface` / `on-surface-variant` | Texto principal / texto secundário |
| `outline` / `outline-variant` | Bordas (1 px) e divisores |
| `inverse-surface` / `inverse-on-surface` / `inverse-primary` | Superfícies invertidas (ex.: snackbar futuro) |

### Tokens semânticos (não são papéis Material)

- `ok` — verde de "ok / tocando / próximo" (estudo §3.1).
- `aviso-fundo` / `aviso-borda` / `aviso-texto` — faixa de aviso.
- `musica` / `musica-container`, `comercial` / `comercial-container`,
  `vinheta` / `vinheta-container`, `hora-certa` /
  `hora-certa-container` — cor por tipo de item (estudo §3.4). Os
  chips são **tonais**: contentor claro + tinta do tipo + texto,
  nunca só cor.

### Aliases antigos

As variáveis antigas (`--fundo`, `--painel`, `--painel-2`, `--borda`,
`--texto`, `--texto-fraco`, `--destaque`, `--no-ar`, `--botao`, ...)
continuam a ser escritas por `aplicarTema()` como aliases dos
papéis, para nada que as usasse deixar de funcionar. A UI atual usa
as variáveis `--md-*`; os aliases são só compatibilidade.

---

## 2. Temas embutidos

| Tema | Esquema | Notas |
|---|---|---|
| **Claro** (padrão) | light | Fundo `#F2F3F5` (surface-container), painéis brancos, primary `#2563EB` |
| **Escuro** | dark | Primary claro `#8AB4F8` (o Material clareia o primary no escuro); elevação tonal, sem sombra |
| **Estúdio** | dark | Escuro quente (tons de madeira/papel), para a luz baixa do estúdio |
| **Alto contraste** | light | Texto e bordas pretos sobre branco; primary `#0033CC`, error `#C00000` |

A escolha persiste em `localStorage`, chave `recordit-tema-v1`
(por operador e por máquina; não há backend de configuração).

---

## 3. Personalizar cores (papéis Material)

No cabeçalho, "Personalizar cores" abre o editor. Os campos são os
papéis que mais mudam a cara da aplicação:

- **Primary** — botões preenchidos, seleção, foco.
- **Secondary** — botões tonais.
- **Surface** — painéis e cartões.
- **Surface container** — fundo da aplicação.
- **On surface** — texto principal.
- **Error / REC** — estado "no ar" (REC) e erro; fica vermelho por
  defeito.

Cada mudança aplica-se logo (**pré-visualização imediata**) e
mostra-se também na amostra do editor (botão preenchido, botão
tonal, botão com contorno, chip de tipo, selo GRAVANDO, texto com
link). A amostra pode esconder-se com o interruptor "Mostrar
pré-visualização". Os contentores e variantes derivam dos papéis
escolhidos (o contentor é o papel misturado com a superfície; o
"on-container" é o papel escurecido), por isso o tema personalizado
mantém-se coerente mesmo mudando só o primary.

**Reposição dos padrões:** "Repor cores do tema claro" repõe só as
cores personalizadas; "Repor padrões (tema claro)" repõe o tema
claro e apaga a preferência guardada.

**Compatibilidade com o valor já guardado:** uma preferência guardada
no formato anterior (`{ fundo, painel, texto, destaque, noAr }`) é
**migrada automaticamente** na leitura — `fundo` →
`surface-container`, `painel` → `surface`, `texto` → `on-surface`,
`destaque` → `primary`, `noAr` → `error` — e guardada já no formato
novo. Um valor inválido ou não migrável cai para o tema claro.

---

## 4. Tipografia (escala Material)

Família de sistema; Roboto é a fonte do Material e, quando
instalada, é a primeira da lista (sem download — o runtime é
offline). Escala em `src/styles.css` (variáveis `--titulo-*`,
`--corpo-*`, `--rotulo-*`):

| Estilo | Tamanho/peso | Uso |
|---|---|---|
| title-large | 22 px / 500 | `h1` (título da app) |
| title-medium | 16 px / 500 | `h2` (título de painel) |
| title-small | 14 px / 500 | `h3` |
| body-large | 16 px / 400 | Texto grande |
| body-medium | 14 px / 400 | Corpo (padrão) |
| body-small | 12 px / 400 | Texto pequeno |
| label-large | 14 px / 500 | Botões, abas |
| label-medium | 12 px / 500 | Chips, estados, botões pequenos |
| label-small | 11 px / 500, caixa alta, tracking 0.05em | Rótulos de painel (estudo §3.2) |

Tempos, relógios e durações usam fonte monoespaçada com
`font-variant-numeric: tabular-nums` (os dígitos não "dançam").

---

## 5. Formas, elevação e componentes

**Escala de formas (fixa, não misturar):**

- **4 px** — listas densas, campos, seletores.
- **12 px** — cartões/painéis.
- **Pill (999 px)** — botões e chips, sempre.

**Elevação:** nível 1 suave nos cartões claros (`0 1px 2px rgb(0 0
0 / 0.08), 0 1px 3px rgb(0 0 0 / 0.06)`). Nos temas escuros a
elevação é **tonal** (superfície mais clara), sem sombra — como manda
o Material. Nada de sombras pesadas nem cards flutuantes.

**Componentes** (`src/styles.css`):

- **Botões** — `.botao-filled` (primary), `.botao-tonal`
  (secondary-container), `.botao` (outlined, padrão),
  `.botao-texto` (sem borda nem fundo), `.botao-rec` (error, REC),
  `.botao-parar` (error outlined), `.botao-pequeno` (32 px).
  `.botao-primario` é alias de `.botao-filled` (compatibilidade).
- **Chips** — `.etiqueta-tipo`: chip tonal por tipo de item
  (música/comercial/vinheta/hora certa), sempre com texto.
- **Cartões** — `.painel`: surface + borda 1 px outline-variant +
  elevação 1.
- **Abas** — `.abas` / `.aba`: navegação por abas Material — texto +
  indicador de 3 px em primary na aba ativa, sem caixas.
- **Interruptor** — `.interruptor`: switch Material (trilho 52×32,
  polegar 16/24 px, selecionado = primary). Usado no editor de
  cores ("Mostrar pré-visualização").
- **Deslizador** — `.deslizador`: slider Material (trilho 4 px,
  polegar 20 px). Usado no corte (split) da gravação, com passos
  de 15 min a 4 h.
- **Campos** — 4 px, borda outline, foco com contorno primary de
  2 px.

---

## 6. Ícones (Material Symbols/Icons)

`src/components/Icone.tsx` — SVGs inline simples no estilo
preenchido 24×24 do Material (play, pause, stop, record, volume,
folder, settings, download, schedule, music, mic, palette, refresh,
check, warning, error, assessment, search). Sem emojis, sem ficheiros
externos, sem rede. Uso: `<Icone nome="play" />` (herda
`currentColor`; `tamanho` em px quando precisar de outro tamanho).

Onde são usados: abas (mic / schedule / assessment), botões REC e
Parar (record / stop), "Personalizar cores" (palette), "Repor"
(refresh), downloads (download), selo de estado (record / stop).

---

## 7. Ficheiros

| Ficheiro | Papel |
|---|---|
| `src/lib/tema.ts` | Papéis Material, 4 temas embutidos, personalização, migração do formato antigo, persistência |
| `src/styles.css` | Variáveis `--md-*`, escala tipográfica, formas, elevação, componentes |
| `src/components/SeletorTema.tsx` | Seletor de tema + editor de papéis com pré-visualização |
| `src/components/Icone.tsx` | Biblioteca de ícones Material (SVG inline) |
| `src/App.tsx` | Abas Material com ícones |
| `src/components/PainelGravacao.tsx` | Ícones REC/parar; corte como deslizador |
| `src/components/Relatorios.tsx` | Botões filled + ícones de download |
| `docs/TEMA.md` | Este documento |

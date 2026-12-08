/**
 * Temas do Record It! — papéis de cor Material Design 3 (Material You).
 *
 * Referência: Material Design 3, "Color roles" e "Color schemes"
 * (m3.material.io/styles/color/roles e /styles/color/schemes).
 * O estudo visual do projeto (research_notes/
 * visuais-automacao-radio-20261208-2015/report.md §3) define a lógica
 * de playout por cima disto: superfícies claras, divisores de 1 px,
 * elevação suave em vez de bordas grossas, densidade compacta mas
 * legível, sem gradientes chamativos nem "cara de IA". O Material
 * Design dá a estrutura (papéis, tipografia, formas, componentes);
 * o estudo dá os valores e as restrições de rádio.
 *
 * Modelo: o mesmo do Play It! — tudo passa por variáveis CSS em
 * `:root` (`src/styles.css`); este módulo só escolhe os valores e os
 * aplica. As variáveis novas são `--md-*` (papéis Material); as
 * variáveis antigas (`--fundo`, `--painel`, `--destaque`, ...) continuam
 * a ser escritas como aliases dos papéis, para nada que as usasse
 * deixar de funcionar.
 *
 * - Tema claro por omissão: superfície #FFFFFF sobre fundo
 *   #F2F3F5 (surface-container), texto #1A1D21, acento #2563EB só
 *   para seleção/foco e botões preenchidos.
 * - O vermelho é estado, não marca: só "no ar" (REC) e erro — é o
 *   papel `error` do Material.
 * - Persistência em `localStorage` (chave `recordit-tema-v1`); não há
 *   backend de configuração neste app — o tema é por operador e por
 *   máquina, guardado no navegador/WebView local.
 * - Compatibilidade: uma preferência guardada pelo formato anterior
 *   (`{ fundo, painel, texto, destaque, noAr }`) é migrada para os
 *   papéis Material na leitura; um valor inválido cai para o claro.
 */

/** Papéis de cor Material Design 3 + tokens semânticos do Record It!. */
export interface CoresTema {
  // Papéis Material — cor principal e contentores.
  primary: string;
  onPrimary: string;
  primaryContainer: string;
  onPrimaryContainer: string;
  secondary: string;
  onSecondary: string;
  secondaryContainer: string;
  onSecondaryContainer: string;
  tertiary: string;
  onTertiary: string;
  tertiaryContainer: string;
  onTertiaryContainer: string;
  // Papéis Material — erro (também é o estado "no ar" / REC).
  error: string;
  onError: string;
  errorContainer: string;
  onErrorContainer: string;
  // Papéis Material — superfícies.
  surface: string;
  surfaceDim: string;
  surfaceBright: string;
  surfaceContainerLowest: string;
  surfaceContainerLow: string;
  surfaceContainer: string;
  surfaceContainerHigh: string;
  surfaceContainerHighest: string;
  surfaceVariant: string;
  onSurface: string;
  onSurfaceVariant: string;
  // Papéis Material — contornos e inversos.
  outline: string;
  outlineVariant: string;
  inverseSurface: string;
  inverseOnSurface: string;
  inversePrimary: string;
  // Tokens semânticos do Record It! (não são papéis Material).
  /** Verde de "ok / tocando / próximo" (estudo §3.1). */
  ok: string;
  /** Faixa de aviso (âmbar): fundo, borda e texto. */
  avisoFundo: string;
  avisoBorda: string;
  avisoTexto: string;
  /** Cor por tipo de item (estudo §3.4): tinta + contentor tonal. */
  musica: string;
  musicaContainer: string;
  comercial: string;
  comercialContainer: string;
  vinheta: string;
  vinhetaContainer: string;
  horaCerta: string;
  horaCertaContainer: string;
}

export type TemaId =
  | "claro"
  | "escuro"
  | "estudio"
  | "alto-contraste"
  | "personalizado";

/**
 * Papéis que o operador pode personalizar (pré-visualização imediata).
 * São os papéis Material que mais mudam a cara da aplicação; os
 * contentores e as variantes derivam destes (ver `obterCores`).
 */
export interface PersonalizacaoTema {
  /** Papel primary — botões preenchidos, seleção, foco. */
  primary: string;
  /** Papel secondary — botões tonais, texto secundário forte. */
  secondary: string;
  /** Papel surface — painéis/cartões. */
  surface: string;
  /** Papel surface-container — fundo da aplicação. */
  surfaceContainer: string;
  /** Papel on-surface — texto principal. */
  onSurface: string;
  /** Papel error — estado "no ar" (REC) e erro. Fica vermelho. */
  error: string;
}

export interface TemaEmbutido {
  id: Exclude<TemaId, "personalizado">;
  rotulo: string;
  descricao: string;
  colorScheme: "light" | "dark";
  cores: CoresTema;
}

/** Tema claro — o padrão (estudo §3.1). */
const CLARO: CoresTema = {
  primary: "#2563EB",
  onPrimary: "#FFFFFF",
  primaryContainer: "#DBEAFE",
  onPrimaryContainer: "#1E40AF",
  secondary: "#475569",
  onSecondary: "#FFFFFF",
  secondaryContainer: "#E2E8F0",
  onSecondaryContainer: "#1E293B",
  tertiary: "#B45309",
  onTertiary: "#FFFFFF",
  tertiaryContainer: "#FEF3C7",
  onTertiaryContainer: "#78350F",
  error: "#DC2626",
  onError: "#FFFFFF",
  errorContainer: "#FEE2E2",
  onErrorContainer: "#991B1B",
  surface: "#FFFFFF",
  surfaceDim: "#E3E6E9",
  surfaceBright: "#FFFFFF",
  surfaceContainerLowest: "#FFFFFF",
  surfaceContainerLow: "#F8F9FA",
  surfaceContainer: "#F2F3F5",
  surfaceContainerHigh: "#E9EBEE",
  surfaceContainerHighest: "#E0E3E7",
  surfaceVariant: "#E8EAED",
  onSurface: "#1A1D21",
  onSurfaceVariant: "#5A636C",
  outline: "#D9DEE3",
  outlineVariant: "#E5E8EB",
  inverseSurface: "#2E3138",
  inverseOnSurface: "#F2F3F5",
  inversePrimary: "#93B4FF",
  ok: "#15803D",
  avisoFundo: "#FFFBEB",
  avisoBorda: "#D97706",
  avisoTexto: "#92400E",
  musica: "#B45309",
  musicaContainer: "#FEF3C7",
  comercial: "#15803D",
  comercialContainer: "#DCFCE7",
  vinheta: "#2563EB",
  vinhetaContainer: "#DBEAFE",
  horaCerta: "#475569",
  horaCertaContainer: "#E2E8F0",
};

/** Tema escuro — opção por operador, nunca o padrão (estudo §3.1). */
const ESCURO: CoresTema = {
  primary: "#8AB4F8",
  onPrimary: "#0B2A5B",
  primaryContainer: "#274690",
  onPrimaryContainer: "#D3E3FD",
  secondary: "#94A3B8",
  onSecondary: "#1E293B",
  secondaryContainer: "#334155",
  onSecondaryContainer: "#E2E8F0",
  tertiary: "#FBBF24",
  onTertiary: "#451A03",
  tertiaryContainer: "#78350F",
  onTertiaryContainer: "#FEF3C7",
  error: "#F87171",
  onError: "#7F1D1D",
  errorContainer: "#7F1D1D",
  onErrorContainer: "#FEE2E2",
  surface: "#101216",
  surfaceDim: "#0B0D10",
  surfaceBright: "#2A2E36",
  surfaceContainerLowest: "#0B0D10",
  surfaceContainerLow: "#181B21",
  surfaceContainer: "#1F232B",
  surfaceContainerHigh: "#2A2F38",
  surfaceContainerHighest: "#353B46",
  surfaceVariant: "#2C313C",
  onSurface: "#E8EAF0",
  onSurfaceVariant: "#9AA3B2",
  outline: "#3A4150",
  outlineVariant: "#2C313C",
  inverseSurface: "#E8EAF0",
  inverseOnSurface: "#1A1D21",
  inversePrimary: "#2563EB",
  ok: "#46A758",
  avisoFundo: "#2A2113",
  avisoBorda: "#F5A524",
  avisoTexto: "#FFD9A0",
  musica: "#FBBF24",
  musicaContainer: "#451A03",
  comercial: "#4ADE80",
  comercialContainer: "#14532D",
  vinheta: "#8AB4F8",
  vinhetaContainer: "#1E3A8A",
  horaCerta: "#94A3B8",
  horaCertaContainer: "#334155",
};

/** "Estúdio" — escuro quente, para a luz baixa do estúdio. */
const ESTUDIO: CoresTema = {
  primary: "#60A5FA",
  onPrimary: "#17233B",
  primaryContainer: "#1E3A5F",
  onPrimaryContainer: "#DBEAFE",
  secondary: "#C4B49A",
  onSecondary: "#2A2118",
  secondaryContainer: "#3A332B",
  onSecondaryContainer: "#EFE9DF",
  tertiary: "#F59E0B",
  onTertiary: "#2A1A00",
  tertiaryContainer: "#451A03",
  onTertiaryContainer: "#FDE68A",
  error: "#EF4444",
  onError: "#450A0A",
  errorContainer: "#7F1D1D",
  onErrorContainer: "#FECACA",
  surface: "#171512",
  surfaceDim: "#100E0C",
  surfaceBright: "#2E2822",
  surfaceContainerLowest: "#100E0C",
  surfaceContainerLow: "#211D19",
  surfaceContainer: "#2A251F",
  surfaceContainerHigh: "#332C24",
  surfaceContainerHighest: "#3D352B",
  surfaceVariant: "#3A332B",
  onSurface: "#EFE9DF",
  onSurfaceVariant: "#A89E8D",
  outline: "#4A4238",
  outlineVariant: "#3A332B",
  inverseSurface: "#EFE9DF",
  inverseOnSurface: "#171512",
  inversePrimary: "#2563EB",
  ok: "#4ADE80",
  avisoFundo: "#2E2415",
  avisoBorda: "#D97706",
  avisoTexto: "#FCD9A0",
  musica: "#F59E0B",
  musicaContainer: "#451A03",
  comercial: "#34D399",
  comercialContainer: "#064E3B",
  vinheta: "#A78BFA",
  vinhetaContainer: "#2E1065",
  horaCerta: "#C4B49A",
  horaCertaContainer: "#3A332B",
};

/** "Alto contraste" — claro, com bordas e texto pretos. */
const ALTO_CONTRASTE: CoresTema = {
  primary: "#0033CC",
  onPrimary: "#FFFFFF",
  primaryContainer: "#BFD0FF",
  onPrimaryContainer: "#001A66",
  secondary: "#000000",
  onSecondary: "#FFFFFF",
  secondaryContainer: "#E5E5E5",
  onSecondaryContainer: "#000000",
  tertiary: "#7C2D12",
  onTertiary: "#FFFFFF",
  tertiaryContainer: "#FFEDD5",
  onTertiaryContainer: "#431407",
  error: "#C00000",
  onError: "#FFFFFF",
  errorContainer: "#FFD5D5",
  onErrorContainer: "#5C0000",
  surface: "#FFFFFF",
  surfaceDim: "#D9D9D9",
  surfaceBright: "#FFFFFF",
  surfaceContainerLowest: "#FFFFFF",
  surfaceContainerLow: "#F2F2F2",
  surfaceContainer: "#EDEDED",
  surfaceContainerHigh: "#E0E0E0",
  surfaceContainerHighest: "#CCCCCC",
  surfaceVariant: "#F2F2F2",
  onSurface: "#000000",
  onSurfaceVariant: "#1A1D21",
  outline: "#000000",
  outlineVariant: "#404040",
  inverseSurface: "#000000",
  inverseOnSurface: "#FFFFFF",
  inversePrimary: "#6699FF",
  ok: "#006400",
  avisoFundo: "#FFFFCC",
  avisoBorda: "#000000",
  avisoTexto: "#000000",
  musica: "#7C2D12",
  musicaContainer: "#FFEDD5",
  comercial: "#006400",
  comercialContainer: "#DCFCE7",
  vinheta: "#0033CC",
  vinhetaContainer: "#DBEAFE",
  horaCerta: "#000000",
  horaCertaContainer: "#E5E5E5",
};

export const TEMAS_EMBUTIDOS: TemaEmbutido[] = [
  {
    id: "claro",
    rotulo: "Claro",
    descricao: "Padrão — fundo cinza muito claro, painéis brancos.",
    colorScheme: "light",
    cores: CLARO,
  },
  {
    id: "escuro",
    rotulo: "Escuro",
    descricao: "Fundo escuro, para a luz baixa do estúdio.",
    colorScheme: "dark",
    cores: ESCURO,
  },
  {
    id: "estudio",
    rotulo: "Estúdio",
    descricao: "Escuro quente, tons de madeira/papel do estúdio.",
    colorScheme: "dark",
    cores: ESTUDIO,
  },
  {
    id: "alto-contraste",
    rotulo: "Alto contraste",
    descricao: "Texto e bordas pretos sobre branco.",
    colorScheme: "light",
    cores: ALTO_CONTRASTE,
  },
];

/** Personalização por omissão: os papéis do tema claro. */
export const PERSONALIZACAO_PADRAO: PersonalizacaoTema = {
  primary: CLARO.primary,
  secondary: CLARO.secondary,
  surface: CLARO.surface,
  surfaceContainer: CLARO.surfaceContainer,
  onSurface: CLARO.onSurface,
  error: CLARO.error,
};

export const TEMA_PADRAO: TemaId = "claro";

const CHAVE_STORAGE = "recordit-tema-v1";

export interface PreferenciaTema {
  id: TemaId;
  personalizado: PersonalizacaoTema;
}

/* ---------- utilitários de cor (para derivar contentores) ---------- */

function hexParaRgb(hex: string): [number, number, number] {
  const n = parseInt(hex.slice(1), 16);
  return [(n >> 16) & 0xff, (n >> 8) & 0xff, n & 0xff];
}

function rgbParaHex(r: number, g: number, b: number): string {
  const dois = (v: number) =>
    Math.round(Math.max(0, Math.min(255, v)))
      .toString(16)
      .padStart(2, "0");
  return `#${dois(r)}${dois(g)}${dois(b)}`;
}

/** Mistura `a` com `b`: `pesoA` (0–1) é a fração de `a` no resultado. */
function misturar(a: string, b: string, pesoA: number): string {
  const [ar, ag, ab] = hexParaRgb(a);
  const [br, bg, bb] = hexParaRgb(b);
  return rgbParaHex(
    ar * pesoA + br * (1 - pesoA),
    ag * pesoA + bg * (1 - pesoA),
    ab * pesoA + bb * (1 - pesoA),
  );
}

const EH_HEX = /^#[0-9a-fA-F]{6}$/;

/* ---------- variáveis CSS ---------- */

/** Variáveis Material (`--md-*`): papel → variável. */
const VARIAVEIS_MD: Array<[keyof CoresTema, string]> = [
  ["primary", "--md-primary"],
  ["onPrimary", "--md-on-primary"],
  ["primaryContainer", "--md-primary-container"],
  ["onPrimaryContainer", "--md-on-primary-container"],
  ["secondary", "--md-secondary"],
  ["onSecondary", "--md-on-secondary"],
  ["secondaryContainer", "--md-secondary-container"],
  ["onSecondaryContainer", "--md-on-secondary-container"],
  ["tertiary", "--md-tertiary"],
  ["onTertiary", "--md-on-tertiary"],
  ["tertiaryContainer", "--md-tertiary-container"],
  ["onTertiaryContainer", "--md-on-tertiary-container"],
  ["error", "--md-error"],
  ["onError", "--md-on-error"],
  ["errorContainer", "--md-error-container"],
  ["onErrorContainer", "--md-on-error-container"],
  ["surface", "--md-surface"],
  ["surfaceDim", "--md-surface-dim"],
  ["surfaceBright", "--md-surface-bright"],
  ["surfaceContainerLowest", "--md-surface-container-lowest"],
  ["surfaceContainerLow", "--md-surface-container-low"],
  ["surfaceContainer", "--md-surface-container"],
  ["surfaceContainerHigh", "--md-surface-container-high"],
  ["surfaceContainerHighest", "--md-surface-container-highest"],
  ["surfaceVariant", "--md-surface-variant"],
  ["onSurface", "--md-on-surface"],
  ["onSurfaceVariant", "--md-on-surface-variant"],
  ["outline", "--md-outline"],
  ["outlineVariant", "--md-outline-variant"],
  ["inverseSurface", "--md-inverse-surface"],
  ["inverseOnSurface", "--md-inverse-on-surface"],
  ["inversePrimary", "--md-inverse-primary"],
  ["ok", "--md-ok"],
  ["avisoFundo", "--md-aviso-fundo"],
  ["avisoBorda", "--md-aviso-borda"],
  ["avisoTexto", "--md-aviso-texto"],
  ["musica", "--md-musica"],
  ["musicaContainer", "--md-musica-container"],
  ["comercial", "--md-comercial"],
  ["comercialContainer", "--md-comercial-container"],
  ["vinheta", "--md-vinheta"],
  ["vinhetaContainer", "--md-vinheta-container"],
  ["horaCerta", "--md-hora-certa"],
  ["horaCertaContainer", "--md-hora-certa-container"],
];

/**
 * Aliases antigos (`--fundo`, `--painel`, `--destaque`, ...), mapeados
 * para os papéis Material — compatibilidade com o formato anterior.
 * A UI atual usa as variáveis `--md-*`; estes aliases existem para
 * nada que os usasse deixar de funcionar.
 */
function aliasesAntigos(cores: CoresTema): Array<[string, string]> {
  return [
    ["--fundo", cores.surfaceContainer],
    ["--painel", cores.surface],
    ["--painel-2", cores.surfaceContainerLow],
    ["--borda", cores.outline],
    ["--texto", cores.onSurface],
    ["--texto-fraco", cores.onSurfaceVariant],
    [
      "--texto-desabilitado",
      misturar(cores.onSurface, cores.surface, 0.45),
    ],
    ["--destaque", cores.primary],
    ["--no-ar", cores.error],
    ["--ok", cores.ok],
    ["--aviso-fundo", cores.avisoFundo],
    ["--aviso-borda", cores.avisoBorda],
    ["--aviso-texto", cores.avisoTexto],
    ["--musica", cores.musica],
    ["--comercial", cores.comercial],
    ["--vinheta", cores.vinheta],
    ["--hora-certa", cores.horaCerta],
    ["--botao", cores.surface],
    ["--botao-texto", cores.onSurface],
  ];
}

/** Cores efetivas de um tema (o personalizado parte do claro). */
export function obterCores(
  id: TemaId,
  personalizado: PersonalizacaoTema = PERSONALIZACAO_PADRAO,
): CoresTema {
  if (id === "personalizado") {
    const p = personalizado;
    const superficie = p.surface;
    const fundo = p.surfaceContainer;
    const texto = p.onSurface;
    // Contentores derivados dos papéis escolhidos pelo operador:
    // o contentor é o papel misturado com a superfície (tom suave),
    // e o "on-container" é o papel escurecido (tom forte legível).
    return {
      ...CLARO,
      primary: p.primary,
      primaryContainer: misturar(p.primary, superficie, 0.15),
      onPrimaryContainer: misturar(p.primary, "#000000", 0.45),
      secondary: p.secondary,
      secondaryContainer: misturar(p.secondary, superficie, 0.15),
      onSecondaryContainer: misturar(p.secondary, "#000000", 0.45),
      error: p.error,
      errorContainer: misturar(p.error, superficie, 0.12),
      onErrorContainer: misturar(p.error, "#000000", 0.45),
      surface: superficie,
      surfaceContainer: fundo,
      surfaceContainerLow: misturar(superficie, fundo, 0.5),
      surfaceContainerHigh: misturar(fundo, texto, 0.92),
      surfaceContainerHighest: misturar(fundo, texto, 0.84),
      surfaceVariant: misturar(fundo, texto, 0.92),
      onSurface: texto,
      onSurfaceVariant: misturar(texto, superficie, 0.6),
      outline: misturar(fundo, texto, 0.75),
      outlineVariant: misturar(fundo, texto, 0.88),
    };
  }
  const embutido = TEMAS_EMBUTIDOS.find((t) => t.id === id);
  return embutido ? embutido.cores : CLARO;
}

function esquemaDeCor(id: TemaId): "light" | "dark" {
  if (id === "personalizado") return "light";
  const embutido = TEMAS_EMBUTIDOS.find((t) => t.id === id);
  return embutido ? embutido.colorScheme : "light";
}

/** Aplica o tema ao documento (variáveis CSS em `:root`). */
export function aplicarTema(
  id: TemaId,
  personalizado: PersonalizacaoTema = PERSONALIZACAO_PADRAO,
): void {
  const cores = obterCores(id, personalizado);
  const raiz = document.documentElement;
  raiz.dataset.tema = id;
  raiz.style.colorScheme = esquemaDeCor(id);
  for (const [chave, variavel] of VARIAVEIS_MD) {
    raiz.style.setProperty(variavel, cores[chave]);
  }
  for (const [variavel, valor] of aliasesAntigos(cores)) {
    raiz.style.setProperty(variavel, valor);
  }
}

const IDS_TEMA: TemaId[] = [
  "claro",
  "escuro",
  "estudio",
  "alto-contraste",
  "personalizado",
];

function personalizacaoValida(valor: unknown): valor is PersonalizacaoTema {
  if (typeof valor !== "object" || valor === null) return false;
  const v = valor as Record<string, unknown>;
  return (
    ["primary", "secondary", "surface", "surfaceContainer", "onSurface", "error"].every(
      (campo) => typeof v[campo] === "string" && EH_HEX.test(v[campo] as string),
    )
  );
}

function preferenciaValida(valor: unknown): valor is PreferenciaTema {
  if (typeof valor !== "object" || valor === null) return false;
  const v = valor as PreferenciaTema;
  return IDS_TEMA.includes(v.id) && personalizacaoValida(v.personalizado);
}

/**
 * Migra uma preferência guardada no formato anterior
 * (`{ fundo, painel, texto, destaque, noAr }`) para os papéis
 * Material. Devolve `null` se o valor não for migrável.
 */
function migrarPreferenciaAntiga(valor: unknown): PreferenciaTema | null {
  if (typeof valor !== "object" || valor === null) return null;
  const v = valor as {
    id?: unknown;
    personalizado?: Record<string, unknown>;
  };
  if (typeof v.id !== "string" || !IDS_TEMA.includes(v.id as TemaId)) {
    return null;
  }
  const antigo = v.personalizado;
  if (typeof antigo !== "object" || antigo === null) return null;
  const campos = ["fundo", "painel", "texto", "destaque", "noAr"];
  if (
    !campos.every(
      (campo) =>
        typeof antigo[campo] === "string" &&
        EH_HEX.test(antigo[campo] as string),
    )
  ) {
    return null;
  }
  return {
    id: v.id as TemaId,
    personalizado: {
      primary: antigo["destaque"] as string,
      secondary: CLARO.secondary,
      surface: antigo["painel"] as string,
      surfaceContainer: antigo["fundo"] as string,
      onSurface: antigo["texto"] as string,
      error: antigo["noAr"] as string,
    },
  };
}

/** Lê a preferência guardada; sem nada guardado, devolve o padrão. */
export function carregarPreferencia(): PreferenciaTema {
  const padrao: PreferenciaTema = {
    id: TEMA_PADRAO,
    personalizado: { ...PERSONALIZACAO_PADRAO },
  };
  try {
    const raw = window.localStorage.getItem(CHAVE_STORAGE);
    if (!raw) return padrao;
    const parsed: unknown = JSON.parse(raw);
    if (preferenciaValida(parsed)) return parsed;
    const migrado = migrarPreferenciaAntiga(parsed);
    if (migrado) {
      // Guarda já no formato novo, para a próxima leitura não migrar.
      guardarPreferencia(migrado);
      return migrado;
    }
    return padrao;
  } catch {
    return padrao;
  }
}

/** Guarda a preferência em `localStorage` (sem backend de config). */
export function guardarPreferencia(pref: PreferenciaTema): void {
  try {
    window.localStorage.setItem(CHAVE_STORAGE, JSON.stringify(pref));
  } catch {
    // Armazenamento indisponível (ex.: WebView restrito): o tema
    // continua a valer nesta sessão, só não persiste.
  }
}

/** Repõe o tema claro e apaga a personalização guardada. */
export function reporPadroes(): PreferenciaTema {
  try {
    window.localStorage.removeItem(CHAVE_STORAGE);
  } catch {
    // Nada a fazer: sem armazenamento, basta aplicar o padrão.
  }
  const padrao: PreferenciaTema = {
    id: TEMA_PADRAO,
    personalizado: { ...PERSONALIZACAO_PADRAO },
  };
  aplicarTema(padrao.id, padrao.personalizado);
  return padrao;
}

/** Aplica o tema guardado (chamar antes do primeiro render). */
export function aplicarTemaGuardado(): PreferenciaTema {
  const pref = carregarPreferencia();
  aplicarTema(pref.id, pref.personalizado);
  return pref;
}

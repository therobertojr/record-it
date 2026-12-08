import { invoke } from "@tauri-apps/api/core";

/**
 * Camada de acesso aos comandos Tauri do Record It!.
 *
 * Regra do projeto (guia §3.2): a UI só desenha estado e só chama
 * comandos Tauri finos. Toda a lógica de rádio vive no `radio-core`
 * (Rust puro) e é alcançada através destes comandos — nunca na UI.
 *
 * Os tipos abaixo espelham os tipos do `radio-core` que o contrato
 * define. ATENÇÃO — TODO (a confirmar quando o `radio-core` ficar
 * estável): os nomes e os campos em snake_case de `EcadRecord`
 * (e de `PlayLogEntry`) têm de ser conferidos com a definição real
 * do crate `radio_core`. Se algum campo divergir, é só aqui (e no
 * `src-tauri/src/lib.rs`) que se ajusta — a UI não muda.
 */

// ---------------------------------------------------------------------------
// Tipos do contrato com o radio-core
// ---------------------------------------------------------------------------

/** Registo de execução musical para o relatório ECAD.
 *  Corresponde, depois de convertido no backend, a
 *  `radio_core::ecad::EcadRecord` (`title`, `artist`, `duration_ms`,
 *  `album`). O backend (`src-tauri/src/lib.rs`, `EntradaEcad` /
 *  `para_ecad_record`) faz essa conversão — a UI envia os campos em
 *  português abaixo e não muda. */
export interface EcadRecord {
  /** Data e hora de início da execução, ex.: "2026-12-08T06:05:12". */
  data_hora: string;
  titulo: string;
  artista: string;
  album: string;
  genero: string;
  /** Duração em segundos. */
  duracao_segundos: number;
  /** Código do item no acervo (ex.: código numérico do spot/música). */
  codigo: string;
  /** SHA-256 do ficheiro tal como estava cadastrado. */
  sha256: string;
}

/** Um ficheiro de gravação encontrado na pasta de gravações. */
export interface GravacaoInfo {
  nome: string;
  caminho: string;
  tamanho_bytes: number;
  modificado_em: string;
}

/** Configuração de uma sessão de gravação (guia §6.2). */
export interface ConfigGravacao {
  /** "loopback" (monitor do SO) | "entrada" (microfone/linha).
   *  O mix bus interno grava-se no Play It! (motor_gravar_mix). */
  fonte: string;
  /** "wav" | "mp3" | "aac" | "opus" — formato de entrega; o ficheiro
   *  de prova é sempre WAV (com SHA-256 no fecho). */
  formato: string;
  /** Bitrate em kbps: 32, 64, 96, 128, 192 ou 320. */
  bitrate_kbps: number;
  /** Corte (split) em minutos: 1, 5, 15, 30, 60, 120, 240, 480, 720 ou 1440. */
  corte_minutos: number;
  /** Pasta base das gravações (os ficheiros vão para `Gravacoes/YYYY-MM-DD/`). */
  pasta: string;
  /** Retenção em dias; gravações mais antigas são apagadas automaticamente. */
  retencao_dias: number;
}

/** Uma linha do log de execução, para o comprovante de anunciante. */
export interface LinhaComprovante {
  data_hora: string;
  codigo: string;
  titulo: string;
  cliente: string;
  duracao_segundos: number;
  ficheiro_gravacao: string;
  /** Posição (timestamp) do spot dentro do ficheiro de gravação, ex.: "00:14:32". */
  timestamp_no_ficheiro: string;
  sha256_gravacao: string;
}

// ---------------------------------------------------------------------------
// Comandos Tauri (definidos em src-tauri/src/lib.rs)
// ---------------------------------------------------------------------------

/** Gera o relatório `.exp` a partir dos registos de execução.
 *  EM PAUSA — não é chamado pela UI (decisão da emissora, 08/12/2026).
 *  O backend valida cada registo com `validate_ecad_record` e gera
 *  cada linha com `to_exp_line` (radio-core). */
export async function gerarRelatorioEcad(
  entradas: EcadRecord[],
): Promise<string> {
  return invoke<string>("gerar_relatorio_ecad", { entradas });
}

/** Gera o mesmo relatório em CSV (para conferência na planilha). */
export async function gerarRelatorioCsv(
  entradas: EcadRecord[],
): Promise<string> {
  return invoke<string>("gerar_relatorio_csv", { entradas });
}

/** Gera o comprovante de veiculação de um anunciante em CSV. */
export async function gerarComprovanteCsv(
  linhas: LinhaComprovante[],
): Promise<string> {
  return invoke<string>("gerar_comprovante_csv", { linhas });
}

/** Calcula o SHA-256 e o MD5 de um ficheiro (via `radio_core::track::hash_file`).
 *  Devolve `[sha256, md5]`. O SHA-256 é o hash de auditoria; o MD5
 *  serve só para compatibilidade/deteção de duplicados. */
export async function calcularHash(
  caminho: string,
): Promise<[string, string]> {
  return invoke<[string, string]>("calcular_hash", { caminho });
}

/** Lista os ficheiros de gravação de uma pasta (ex.: `Gravacoes/2026-12-08`). */
export async function listarGravacoes(pasta: string): Promise<GravacaoInfo[]> {
  return invoke<GravacaoInfo[]>("listar_gravacoes", { pasta });
}

/**
 * Inicia a gravação a partir de um dispositivo de entrada do SO.
 * `dispositivo` é o nome do dispositivo (null = por omissão).
 * A captura é real (cpal + Gravador do radio-core); o ficheiro de
 * prova é WAV, com SHA-256 no fecho.
 */
export async function iniciarGravacao(
  config: ConfigGravacao,
  dispositivo: string | null,
): Promise<string> {
  return invoke<string>("iniciar_gravacao", { config, dispositivo });
}

/** Para a gravação e devolve um resumo da sessão (segmentos + SHA-256). */
export async function pararGravacao(): Promise<string> {
  return invoke<string>("parar_gravacao");
}

/** Dispositivos de entrada disponíveis (nomes do cpal). */
export async function dispositivosEntrada(): Promise<string[]> {
  return invoke<string[]>("dispositivos_entrada");
}

/** Lista as gravações de uma pasta base, recursivamente (inclui as pastas por dia). */
export async function listarGravacoesRecursivo(
  pasta: string,
): Promise<GravacaoInfo[]> {
  return invoke<GravacaoInfo[]>("listar_gravacoes_recursivo", { pasta });
}

/** Exporta a lista de gravações de uma pasta base em CSV. */
export async function exportarGravacoesCsv(pasta: string): Promise<string> {
  return invoke<string>("exportar_gravacoes_csv", { pasta });
}

/** Estimativa de tamanho para um bitrate (por hora e por dia,
 *  ficheiro de entrega e prova WAV). */
export async function estimativaTamanho(bitrateKbps: number): Promise<string> {
  return invoke<string>("estimativa_tamanho", { bitrateKbps });
}

/** Informação sobre o diretório das gravações (existe, espaço livre,
 *  consumo estimado por dia). */
export async function infoDiretorio(
  pasta: string,
  bitrateKbps: number,
): Promise<string> {
  return invoke<string>("info_diretorio", { pasta, bitrateKbps });
}

/** Limpeza das gravações antigas a pedido do operador. `proteger` é
 *  o caminho de um ficheiro que nunca deve ser apagado (ex.: o
 *  segmento em gravação). */
export async function limparGravacoesAntigas(
  pasta: string,
  retencaoDias: number,
  proteger: string | null,
): Promise<string> {
  return invoke<string>("limpar_gravacoes_antigas_cmd", {
    pasta,
    retencaoDias,
    proteger,
  });
}

/** Compacta a base de índice das gravações (`radio.db`, VACUUM +
 *  ANALYZE) e devolve o tamanho antes e depois. */
export async function compactarBaseDados(pasta: string): Promise<string> {
  return invoke<string>("compactar_base_dados_cmd", { pasta });
}

/** Relatório de músicas executadas (CSV), a partir do log do Play It!. */
export async function relatorioMusicasDoLog(logCsv: string): Promise<string> {
  return invoke<string>("relatorio_musicas_do_log", { logCsv });
}

/** Relatório de spots executados (CSV), a partir do log do Play It!. */
export async function relatorioSpotsDoLog(logCsv: string): Promise<string> {
  return invoke<string>("relatorio_spots_do_log", { logCsv });
}

/** Relatório de músicas por execução em CSV (formato próprio documentado), a partir do log. */
export async function relatorioEcadCsvDoLog(logCsv: string): Promise<string> {
  return invoke<string>("relatorio_ecad_csv_do_log", { logCsv });
}

/** Relatório de auditoria agregado por ficheiro (CSV), a partir do log do Play It!.
 *  Uma linha por ficheiro: nome, título/artista (ID3 do cadastro), código,
 *  número de veiculações, primeira e última veiculação e lista de horários. */
export async function relatorioAuditoriaCsvDoLog(
  logCsv: string,
): Promise<string> {
  return invoke<string>("relatorio_auditoria_csv_do_log", { logCsv });
}

// ---------------------------------------------------------------------------
// Utilitários locais (sem Tauri)
// ---------------------------------------------------------------------------

/** Descarrega um texto como ficheiro no navegador/WebView. */
export function descarregarTexto(
  nomeFicheiro: string,
  conteudo: string,
  tipoMime = "text/plain;charset=utf-8",
): void {
  const blob = new Blob([conteudo], { type: tipoMime });
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = nomeFicheiro;
  a.click();
  URL.revokeObjectURL(url);
}

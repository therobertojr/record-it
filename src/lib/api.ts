import { invoke } from "@tauri-apps/api/core";
import { open } from "@tauri-apps/plugin-dialog";

/**
 * Camada de acesso aos comandos Tauri do Record It!.
 *
 * Regra do projeto (guia §3.2): a UI só desenha estado e só chama
 * comandos Tauri finos. Toda a lógica de rádio vive no `radio-core`
 * (Rust puro) e é alcançada através destes comandos — nunca na UI.
 *
 * Os tipos abaixo espelham os tipos do `radio-core` que o contrato
 * define. Se algum campo divergir, é só aqui (e no
 * `src-tauri/src/lib.rs`) que se ajusta — a UI não muda.
 */

// ---------------------------------------------------------------------------
// Tipos do contrato com o radio-core
// ---------------------------------------------------------------------------

/** Registo de execução musical para o relatório em CSV (a
 *  exportação `.exp` está em pausa e o comando foi removido da API,
 *  AU-M26). Os campos seguem o formato que a UI envia e o backend
 *  (`src-tauri/src/lib.rs`, `EntradaEcad`) consome. */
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
  /** "loopback" (monitor do SO, só no Linux — no Windows é recusado,
   *  DOC-C1: o cpal não expõe o loopback WASAPI) | "entrada"
   *  (microfone/linha). O mix bus interno grava-se no Play It!
   *  (motor_gravar_mix). */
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

/** Uma entrada do log de execução do Play It!, para a Linha do
 *  Tempo (AU-M25). `started_at` vem em ISO 8601 na hora da emissora
 *  (ex.: "2026-12-08T06:05:00-03:00"). */
export interface ItemLogTimeline {
  started_at: string;
  ended_at: string | null;
  codigo: string | null;
  titulo: string;
  artista: string;
  tipo: string;
  foi_ao_ar: boolean;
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

/** Gera o relatório em CSV (para conferência na planilha). */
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
 * prova é WAV, com SHA-256 no fecho. Devolve a mensagem para o
 * operador E o nome real do ficheiro que a gravação vai escrever
 * (o backend calcula-o — antes a UI previa-o com o relógio do
 * browser, com a corrida de 1 s do AU-N1 residual).
 */
export interface InicioGravacao {
  mensagem: string;
  ficheiro: string;
}

export async function iniciarGravacao(
  config: ConfigGravacao,
  dispositivo: string | null,
): Promise<InicioGravacao> {
  return invoke<InicioGravacao>("iniciar_gravacao", { config, dispositivo });
}

/** Para a gravação e devolve um resumo da sessão (segmentos + SHA-256). */
export async function pararGravacao(): Promise<string> {
  return invoke<string>("parar_gravacao");
}

/** Dispositivos de entrada disponíveis (nomes do cpal). */
export async function dispositivosEntrada(): Promise<string[]> {
  return invoke<string[]>("dispositivos_entrada");
}

/** Amostras descartadas pela captura em curso por o anel estar cheio
 *  (AU-A15, AU-N5). Sem gravação em curso, devolve 0. */
export async function amostrasDescartadas(): Promise<number> {
  return invoke<number>("amostras_descartadas");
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

/** Lê o log de execução do Play It! a partir de um ficheiro CSV
 *  (Linha do Tempo, AU-M25). */
export async function lerLogExecucao(
  caminho: string,
): Promise<ItemLogTimeline[]> {
  return invoke<ItemLogTimeline[]>("ler_log_execucao", { caminho });
}

/** Lê o log de execução do Play It! de HOJE a partir da pasta base
 *  (A3): o CSV diário `<base>/Logs/log-AAAA-MM-DD.csv`, sem colar
 *  manual. Erro quando o ficheiro ainda não existe. */
export async function lerLogDoDiaCsv(pastaBase: string): Promise<string> {
  return invoke<string>("ler_log_do_dia_csv", { pastaBase });
}

/** Lê o log de execução do Play It! de HOJE a partir da pasta base
 *  (A3), já convertido nas entradas da Linha do Tempo. */
export async function lerLogDoDia(
  pastaBase: string,
): Promise<ItemLogTimeline[]> {
  return invoke<ItemLogTimeline[]>("ler_log_do_dia", { pastaBase });
}

// ---------------------------------------------------------------------------
// Seletor nativo de ficheiro/pasta (AU-A3)
// ---------------------------------------------------------------------------

/** Abre o seletor nativo de pastas. Devolve o caminho escolhido ou
 *  `null` se o operador cancelar. */
export async function escolherPasta(
  titulo = "Escolher pasta",
): Promise<string | null> {
  const escolhido = await open({
    title: titulo,
    directory: true,
    multiple: false,
  });
  return typeof escolhido === "string" ? escolhido : null;
}

/** Abre o seletor nativo de ficheiros (só CSV do log de execução).
 *  Devolve o caminho escolhido ou `null` se o operador cancelar. */
export async function escolherFicheiroLog(): Promise<string | null> {
  const escolhido = await open({
    title: "Escolher o log de execução (CSV)",
    multiple: false,
    filters: [{ name: "Log de execução (CSV)", extensions: ["csv"] }],
  });
  return typeof escolhido === "string" ? escolhido : null;
}

// ---------------------------------------------------------------------------
// Utilitários locais (sem Tauri)
// ---------------------------------------------------------------------------

/** Diz se a app está a correr dentro do Tauri (e não no navegador). */
export function estaNoTauri(): boolean {
  return "__TAURI_INTERNALS__" in window || "__TAURI__" in window;
}

// ─── Login de operadores (item 0.4, AU-C3/AU-A1/AU-M12/AU-M41) ──────
//
// A app arranca em modo "sem operador": sem sessão, funciona como
// Visitante (só leitura — relatórios e Arquivo). A sessão vive só em
// memória no backend — NÃO persiste entre arranques: o login é feito
// a cada arranque. O hash da senha nunca sai do backend: a UI só
// recebe nome, nível e o sinalizador `trocarSenha`. A gestão de
// operadores (criar/desativar/repor senha) vive no Make It! (vista
// de administração, só Admin).

/** Nível de um operador: "admin" | "operador" | "visitante". */
export type NivelOperador = "admin" | "operador" | "visitante";

/** A sessão, tal como o backend a devolve (sem hash). */
export interface SessaoInfo {
  nome: string;
  nivel: NivelOperador;
  /** `true` enquanto a senha for temporária: a troca é obrigatória
   *  antes de operar (ex.: primeiro login do Admin `admin`). */
  trocarSenha: boolean;
}

/** Um operador na lista da tela de login (só ativos; sem hash). */
export interface OperadorLogin {
  nome: string;
  nivel: NivelOperador;
}

/** Rótulo legível do nível. */
export const ROTULO_NIVEL: Record<NivelOperador, string> = {
  admin: "Admin",
  operador: "Operador",
  visitante: "Visitante",
};

/** Operadores ativos para a lista da tela de login. */
export async function listarOperadoresLogin(): Promise<OperadorLogin[]> {
  return invoke<OperadorLogin[]>("listar_operadores_login");
}

/** Autentica um operador e abre a sessão (só em memória). */
export async function iniciarSessaoOperador(
  nome: string,
  senha: string,
): Promise<SessaoInfo> {
  return invoke<SessaoInfo>("iniciar_sessao_operador", { nome, senha });
}

/** A sessão atual (`null` = sem operador, modo Visitante). */
export async function sessaoOperadorAtual(): Promise<SessaoInfo | null> {
  return invoke<SessaoInfo | null>("sessao_operador_atual");
}

/** Termina a sessão (logout): a app volta ao modo Visitante. */
export async function terminarSessaoOperador(): Promise<void> {
  return invoke<void>("terminar_sessao_operador");
}

/** Altera a própria senha (precisa da senha atual). */
export async function alterarSenhaOperador(
  nome: string,
  senhaAtual: string,
  senhaNova: string,
): Promise<SessaoInfo> {
  return invoke<SessaoInfo>("alterar_senha_operador", {
    nome,
    senhaAtual,
    senhaNova,
  });
}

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

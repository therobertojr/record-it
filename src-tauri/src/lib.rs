//! Record It! — camada Tauri (IPC fino).
//!
//! Regra do projeto (guia §3.2): estes comandos são FINOS — não há
//! lógica de rádio aqui. Cada comando delega no `radio-core` (crate
//! Rust pura) ou faz apenas I/O de ficheiros / gestão de estado da
//! sessão de gravação. A UI (React) só chama estes comandos.
//!
//! # Contrato com o `radio-core` (NÃO inventar outra API)
//!
//! O crate `radio_core` expõe, segundo o contrato entre os módulos:
//! - `play_log::{PlayLog, PlayLogEntry}` — log de execução do Play It!
//!   (fonte da verdade dos relatórios; usado no v1, quando o Record It!
//!   passar a ler o log do dia em vez dos dados de exemplo).
//! - `track::{compute_sha256, compute_md5, hash_file, Track}` — hashes
//!   e cadastro de faixas (ID3 + SHA-256).
//! - `ecad::{EcadRecord, validate_ecad_record, to_exp_line}` — registo
//!   ECAD, validação de layout e geração da linha `.exp`.
//!
//! TODO (a confirmar quando o `radio-core` ficar estável — ele está a
//! ser construído em paralelo): as assinaturas assumidas neste ficheiro
//! são
//! - `validate_ecad_record(&EcadRecord) -> Result<(), String>`
//! - `to_exp_line(&EcadRecord) -> Result<String, String>`
//! - `hash_file(&Path) -> Result<(String, String), String>`,
//!   em que o par é `(sha256, md5)`
//! - os campos de `EcadRecord` em snake_case usados abaixo
//!   (`data_hora`, `titulo`, `artista`, `album`, `genero`,
//!   `duracao_segundos`, `codigo`, `sha256`).
//! Se alguma assinatura ou campo divergir da definição real do
//! `radio_core`, o ajuste é feito SÓ neste ficheiro (e em
//! `src/lib/api.ts`) — a UI não muda.
//!
//! # A gravação é prova
//!
//! O Record It! NÃO permite editar a gravação (guia §6.5). Não existe
//! — nem pode vir a existir neste módulo — nenhum comando de corte,
//! apagamento de trecho ou reescrita de um ficheiro de gravação.
//! Cada ficheiro de gravação regista o seu SHA-256 no fecho, para
//! detetar adulteração posterior.

use radio_core::ecad::{to_exp_line, validate_ecad_record, EcadRecord};
use radio_core::track::hash_file;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

// ---------------------------------------------------------------------------
// Tipos de IPC (espelham `src/lib/api.ts`)
// ---------------------------------------------------------------------------

/// Um ficheiro de gravação encontrado numa pasta.
#[derive(Debug, Clone, Serialize)]
pub struct GravacaoInfo {
    pub nome: String,
    pub caminho: String,
    pub tamanho_bytes: u64,
    /// Data/hora da última modificação, em ISO 8601 (UTC), ex.:
    /// "2026-12-08T06:00:00Z".
    pub modificado_em: String,
}

/// Configuração de uma sessão de gravação (guia §6.2).
#[derive(Debug, Clone, Deserialize)]
pub struct ConfigGravacao {
    /// "mix_interno" | "loopback" | "ambas"
    pub fonte: String,
    /// "mp3" | "aac" | "opus"
    pub formato: String,
    pub bitrate_kbps: u32,
    pub corte_minutos: u32,
    /// Pasta base; os ficheiros vão para `<pasta>/YYYY-MM-DD/`.
    pub pasta: String,
    pub retencao_dias: u32,
}

/// Uma linha do comprovante de veiculação de um anunciante.
#[derive(Debug, Clone, Deserialize)]
pub struct LinhaComprovante {
    pub data_hora: String,
    pub codigo: String,
    pub titulo: String,
    pub cliente: String,
    pub duracao_segundos: u64,
    pub ficheiro_gravacao: String,
    pub timestamp_no_ficheiro: String,
    pub sha256_gravacao: String,
}

/// Estado de uma sessão de gravação em curso (esqueleto — ver
/// `iniciar_gravacao`).
#[derive(Debug, Clone)]
struct SessaoGravacao {
    config: ConfigGravacao,
    /// Início da sessão, em segundos desde a época Unix (UTC).
    inicio_epoch_s: u64,
    ficheiro_atual: String,
}

struct EstadoApp {
    sessao: Mutex<Option<SessaoGravacao>>,
}

// ---------------------------------------------------------------------------
// Utilitários (só std — sem dependências extra)
// ---------------------------------------------------------------------------

/// Converte segundos desde a época Unix (UTC) em
/// (ano, mês, dia, hora, minuto, segundo).
///
/// Algoritmo civil-a-partir-de-dias (Howard Hinnant), sem dependência
/// de crate de datas. TODO: usar a hora LOCAL da emissora em vez de
/// UTC quando houver um relógio local no `radio-core` (o nome do
/// ficheiro de gravação e os timestamps do relatório devem seguir o
/// relógio da emissora, não o UTC).
fn civil_de_epoch(segundos: u64) -> (u32, u32, u32, u32, u32, u32) {
    let dias = (segundos / 86_400) as i64;
    let resto = segundos % 86_400;
    let hora = (resto / 3600) as u32;
    let minuto = ((resto % 3600) / 60) as u32;
    let segundo = (resto % 60) as u32;

    let z = dias + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64; // [0, 146096]
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365; // [0, 399]
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // [0, 365]
    let mp = (5 * doy + 2) / 153; // [0, 11]
    let dia = (doy - (153 * mp + 2) / 5 + 1) as u32; // [1, 31]
    let mes = if mp < 10 { mp + 3 } else { mp - 9 } as u32; // [1, 12]
    let ano = (if mes <= 2 { y + 1 } else { y }) as u32;
    (ano, mes, dia, hora, minuto, segundo)
}

fn iso_de_epoch(segundos: u64) -> String {
    let (a, m, d, h, mi, s) = civil_de_epoch(segundos);
    format!("{a:04}-{m:02}-{d:02}T{h:02}:{mi:02}:{s:02}Z")
}

fn agora_epoch_s() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Nome do ficheiro de gravação (guia §6.2):
/// `YYYY-MM-DD_HH-MM-SS_fonte.ext`
/// ex.: `2026-12-08_06-00-00_mix.mp3`.
fn nome_ficheiro_gravacao(
    inicio_epoch_s: u64,
    fonte: &str,
    formato: &str,
) -> String {
    let (a, m, d, h, mi, s) = civil_de_epoch(inicio_epoch_s);
    let rotulo_fonte = match fonte {
        "mix_interno" => "mix",
        "loopback" => "loopback",
        "ambas" => "mix+loopback",
        outro => outro,
    };
    format!("{a:04}-{m:02}-{d:02}_{h:02}-{mi:02}-{s:02}_{rotulo_fonte}.{formato}")
}

/// Escapa um campo para CSV (RFC 4180): envolve em aspas se contiver
/// vírgula, aspas ou quebra de linha, e duplica as aspas internas.
fn csv_campo(valor: &str) -> String {
    if valor.contains(',') || valor.contains('"') || valor.contains('\n') {
        format!("\"{}\"", valor.replace('"', "\"\""))
    } else {
        valor.to_string()
    }
}

fn caminho_gravacoes_do_dia(config: &ConfigGravacao, inicio_epoch_s: u64) -> PathBuf {
    let (a, m, d, _, _, _) = civil_de_epoch(inicio_epoch_s);
    Path::new(&config.pasta).join(format!("{a:04}-{m:02}-{d:02}"))
}

// ---------------------------------------------------------------------------
// Comandos Tauri
// ---------------------------------------------------------------------------

/// Gera o relatório ECAD (.exp) a partir dos registos de execução.
///
/// Cada registo é validado com `validate_ecad_record` e cada linha é
/// gerada com `to_exp_line` (radio-core). Se QUALQUER registo falhar
/// na validação, o relatório NÃO é emitido: o erro indica o registo e
/// o motivo, para o operador corrigir o cadastro em vez de enviar um
/// `.exp` inválido ao ECAD.
///
/// AVISO: o layout `.exp` real ainda precisa de ser confirmado com o
/// ECAD (ou com um `.exp` real da emissora). Este comando NÃO inventa
/// o layout definitivo — ele usa o layout que o `radio-core` validar
/// (ver `docs/RELATORIOS.md`).
#[tauri::command]
fn gerar_relatorio_ecad(entradas: Vec<EcadRecord>) -> Result<String, String> {
    let mut linhas: Vec<String> = Vec::with_capacity(entradas.len());
    for (i, entrada) in entradas.iter().enumerate() {
        validate_ecad_record(entrada)
            .map_err(|e| format!("Registo {} inválido para o ECAD: {e}", i + 1))?;
        let linha = to_exp_line(entrada)
            .map_err(|e| format!("Registo {}: falha ao gerar a linha .exp: {e}", i + 1))?;
        linhas.push(linha);
    }
    Ok(linhas.join("\n"))
}

/// Gera o mesmo relatório em CSV, para conferência na planilha.
/// (CSV gerado localmente, em Rust puro — não passa pelo layout `.exp`.)
#[tauri::command]
fn gerar_relatorio_csv(entradas: Vec<EcadRecord>) -> Result<String, String> {
    let mut saida = String::from(
        "data_hora,codigo,titulo,artista,album,genero,duracao_segundos,sha256\n",
    );
    for e in &entradas {
        saida.push_str(&format!(
            "{},{},{},{},{},{},{},{}\n",
            csv_campo(&e.data_hora),
            csv_campo(&e.codigo),
            csv_campo(&e.titulo),
            csv_campo(&e.artista),
            csv_campo(&e.album),
            csv_campo(&e.genero),
            e.duracao_segundos,
            csv_campo(&e.sha256),
        ));
    }
    Ok(saida)
}

/// Gera o comprovante de veiculação de um anunciante em CSV: cliente,
/// spot (código + título), data/hora de cada veiculação, duração,
/// ficheiro de gravação correspondente + timestamp dentro do ficheiro
/// e SHA-256 da gravação (para o anunciante verificar o ficheiro).
#[tauri::command]
fn gerar_comprovante_csv(linhas: Vec<LinhaComprovante>) -> Result<String, String> {
    let mut saida = String::from(
        "data_hora,codigo,titulo,cliente,duracao_segundos,ficheiro_gravacao,timestamp_no_ficheiro,sha256_gravacao\n",
    );
    for l in &linhas {
        saida.push_str(&format!(
            "{},{},{},{},{},{},{},{}\n",
            csv_campo(&l.data_hora),
            csv_campo(&l.codigo),
            csv_campo(&l.titulo),
            csv_campo(&l.cliente),
            l.duracao_segundos,
            csv_campo(&l.ficheiro_gravacao),
            csv_campo(&l.timestamp_no_ficheiro),
            csv_campo(&l.sha256_gravacao),
        ));
    }
    Ok(saida)
}

/// Calcula o SHA-256 e o MD5 de um ficheiro, via
/// `radio_core::track::hash_file`.
///
/// Devolve `(sha256, md5)`. O SHA-256 é o hash de auditoria; o MD5
/// serve só para compatibilidade/deteção de duplicados — nunca como
/// prova de integridade (guia §6.3).
#[tauri::command]
fn calcular_hash(caminho: String) -> Result<(String, String), String> {
    hash_file(Path::new(&caminho))
        .map_err(|e| format!("Não foi possível calcular o hash de {caminho}: {e}"))
}

/// Lista os ficheiros de gravação de uma pasta
/// (ex.: `Gravacoes/2026-12-08`), ordenados por nome. Só entram
/// ficheiros de áudio de gravação (mp3, aac, opus, m4a, wav); a pasta
/// pode não existir — nesse caso devolve uma lista vazia.
#[tauri::command]
fn listar_gravacoes(pasta: String) -> Result<Vec<GravacaoInfo>, String> {
    let dir = Path::new(&pasta);
    if !dir.exists() {
        return Ok(Vec::new());
    }
    let entradas = fs::read_dir(dir)
        .map_err(|e| format!("Não foi possível ler a pasta {pasta}: {e}"))?;
    let mut lista: Vec<GravacaoInfo> = Vec::new();
    for entrada in entradas {
        let entrada = entrada.map_err(|e| format!("Erro ao ler a pasta {pasta}: {e}"))?;
        let caminho = entrada.path();
        let eh_audio = caminho
            .extension()
            .and_then(|ext| ext.to_str())
            .map(|ext| matches!(ext.to_ascii_lowercase().as_str(), "mp3" | "aac" | "opus" | "m4a" | "wav"))
            .unwrap_or(false);
        if !caminho.is_file() || !eh_audio {
            continue;
        }
        let meta = fs::metadata(&caminho)
            .map_err(|e| format!("Não foi possível ler os metadados de {}: {e}", caminho.display()))?;
        let modificado = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| iso_de_epoch(d.as_secs()))
            .unwrap_or_default();
        lista.push(GravacaoInfo {
            nome: caminho
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            caminho: caminho.to_string_lossy().into_owned(),
            tamanho_bytes: meta.len(),
            modificado_em: modificado,
        });
    }
    lista.sort_by(|a, b| a.nome.cmp(&b.nome));
    Ok(lista)
}

/// Inicia a gravação.
///
/// ESQUELETO DOCUMENTADO — Prompt 5 do guia (§8.4). A captura real do
/// mix bus interno / loopback WASAPI (Windows) e PipeWire/PulseAudio
/// (Linux) AINDA NÃO EXISTE neste scaffold: não foi inventada nenhuma
/// API de captura de áudio (ver AGENTS.md §3). Este comando apenas:
/// 1. valida a configuração (fonte, formato, bitrate, corte, retenção);
/// 2. guarda a sessão em memória;
/// 3. calcula o nome do primeiro ficheiro
///    (`<pasta>/YYYY-MM-DD/YYYY-MM-DD_HH-MM-SS_fonte.ext`).
///
/// Quando a captura existir, é este comando que a arranca — a UI não
/// muda. Até lá, o comando devolve uma mensagem a dizer
/// explicitamente que a captura ainda não está implementada, para
/// ninguém confundir o esqueleto com uma gravação real.
#[tauri::command]
fn iniciar_gravacao(
    config: ConfigGravacao,
    estado: tauri::State<EstadoApp>,
) -> Result<String, String> {
    if !matches!(config.fonte.as_str(), "mix_interno" | "loopback" | "ambas") {
        return Err(format!("Fonte desconhecida: {}", config.fonte));
    }
    if !matches!(config.formato.as_str(), "mp3" | "aac" | "opus") {
        return Err(format!("Formato desconhecido: {}", config.formato));
    }
    if !matches!(config.bitrate_kbps, 32 | 64 | 96 | 128 | 192 | 320) {
        return Err(format!("Bitrate inválido: {} kbps", config.bitrate_kbps));
    }
    if !matches!(config.corte_minutos, 15 | 30 | 60 | 120 | 240) {
        return Err(format!("Corte inválido: {} minutos", config.corte_minutos));
    }
    if config.retencao_dias == 0 {
        return Err("A retenção tem de ser de pelo menos 1 dia.".to_string());
    }

    let mut sessao = estado
        .sessao
        .lock()
        .map_err(|_| "Estado da gravação bloqueado.".to_string())?;
    if sessao.is_some() {
        return Err("Já existe uma gravação em curso. Pare-a antes de iniciar outra.".to_string());
    }

    let inicio = agora_epoch_s();
    let ficheiro = nome_ficheiro_gravacao(inicio, &config.fonte, &config.formato);
    let pasta_dia = caminho_gravacoes_do_dia(&config, inicio);
    *sessao = Some(SessaoGravacao {
        config: config.clone(),
        inicio_epoch_s: inicio,
        ficheiro_atual: ficheiro.clone(),
    });

    Ok(format!(
        "Sessão de gravação registada (ESQUELETO — captura de áudio ainda por implementar, Prompt 5).\n\
         Fonte: {fonte} | Formato: {formato} {bitrate} kbps | Corte: {corte} min | Retenção: {retencao} dias\n\
         Primeiro ficheiro (previsto): {pasta}/{ficheiro}\n\
         ATENÇÃO: nenhum áudio está a ser gravado neste scaffold — a captura do mix bus / loopback ainda não existe.",
        fonte = config.fonte,
        formato = config.formato,
        bitrate = config.bitrate_kbps,
        corte = config.corte_minutos,
        retencao = config.retencao_dias,
        pasta = pasta_dia.to_string_lossy(),
        ficheiro = ficheiro,
    ))
}

/// Para a gravação e devolve um resumo da sessão.
///
/// Quando a captura existir, é aqui que o ficheiro é fechado e o seu
/// SHA-256 é registado no índice de gravações (guia §6.5). Neste
/// scaffold, apenas encerra a sessão registada em memória.
#[tauri::command]
fn parar_gravacao(estado: tauri::State<EstadoApp>) -> Result<String, String> {
    let mut sessao = estado
        .sessao
        .lock()
        .map_err(|_| "Estado da gravação bloqueado.".to_string())?;
    let s = sessao
        .take()
        .ok_or_else(|| "Não há nenhuma gravação em curso.".to_string())?;
    let duracao_s = agora_epoch_s().saturating_sub(s.inicio_epoch_s);
    Ok(format!(
        "Sessão de gravação parada (esqueleto).\n\
         Ficheiro: {}\n\
         Duração registada: {} s\n\
         TODO (Prompt 5): ao fechar o ficheiro real, calcular e registar o seu SHA-256 no índice de gravações.",
        s.ficheiro_atual, duracao_s,
    ))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(EstadoApp {
            sessao: Mutex::new(None),
        })
        .invoke_handler(tauri::generate_handler![
            gerar_relatorio_ecad,
            gerar_relatorio_csv,
            gerar_comprovante_csv,
            calcular_hash,
            listar_gravacoes,
            iniciar_gravacao,
            parar_gravacao
        ])
        .run(tauri::generate_context!())
        .expect("Erro ao iniciar o Record It!");
}

// ---------------------------------------------------------------------------
// Testes (só funções puras — não dependem do radio-core nem de áudio)
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn civil_de_epoch_2026_12_08_06_00_00_utc() {
        // 2026-12-08T06:00:00Z = 1796776800 segundos desde a época.
        assert_eq!(
            civil_de_epoch(1_796_776_800),
            (2026, 12, 8, 6, 0, 0)
        );
    }

    #[test]
    fn nome_ficheiro_gravacao_formato_do_guia() {
        assert_eq!(
            nome_ficheiro_gravacao(1_796_776_800, "mix_interno", "mp3"),
            "2026-12-08_06-00-00_mix.mp3"
        );
        assert_eq!(
            nome_ficheiro_gravacao(1_796_776_800, "loopback", "aac"),
            "2026-12-08_06-00-00_loopback.aac"
        );
    }

    #[test]
    fn csv_campo_escapa_virgulas_e_aspas() {
        assert_eq!(csv_campo("simples"), "simples");
        assert_eq!(csv_campo("a,b"), "\"a,b\"");
        assert_eq!(csv_campo("diz \"olá\""), "\"diz \"\"olá\"\"\"");
    }

    #[test]
    fn gerar_relatorio_csv_vazio_so_tem_cabecalho() {
        let csv = gerar_relatorio_csv(Vec::new()).expect("CSV vazio");
        assert!(csv.starts_with("data_hora,codigo,titulo,artista,album,genero,duracao_segundos,sha256\n"));
        assert_eq!(csv.lines().count(), 1);
    }

    #[test]
    fn gerar_relatorio_ecad_vazio_e_ok() {
        let exp = gerar_relatorio_ecad(Vec::new()).expect(".exp vazio");
        assert_eq!(exp, "");
    }

    #[test]
    fn listar_gravacoes_pasta_inexistente_devolve_vazio() {
        let lista = listar_gravacoes("pasta-que-nao-existe-12345".to_string())
            .expect("pasta inexistente");
        assert!(lista.is_empty());
    }

    #[test]
    fn listar_gravacoes_so_lista_audio() {
        let dir = std::env::temp_dir().join("record_it_teste_listar");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("criar pasta de teste");
        fs::write(dir.join("2026-12-08_06-00-00_mix.mp3"), b"fake").unwrap();
        fs::write(dir.join("notas.txt"), b"nao e audio").unwrap();
        let lista = listar_gravacoes(dir.to_string_lossy().into_owned())
            .expect("listar pasta de teste");
        assert_eq!(lista.len(), 1);
        assert_eq!(lista[0].nome, "2026-12-08_06-00-00_mix.mp3");
        assert_eq!(lista[0].tamanho_bytes, 4);
        let _ = fs::remove_dir_all(&dir);
    }
}

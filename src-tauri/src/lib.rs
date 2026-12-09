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
//!   e validação de layout do `.exp` (código guardado, ver abaixo).
//! - `relatorio::relatorio_auditoria_csv` — relatório de auditoria
//!   agregado por ficheiro, em CSV (o relatório de auditoria da
//!   emissora desde 08/12/2026).
//!
//! **Exportação `.exp` em pausa (decisão da emissora, 08/12/2026):**
//! o relatório de auditoria é o CSV simples; a exportação `.exp`
//! não é oferecida na UI nem nas docs de entrega. O comando
//! `gerar_relatorio_ecad` e o código do `radio-core` (`ecad.rs`,
//! `to_exp_line` a devolver `Err` de propósito) ficam guardados para
//! o dia em que a emissora voltar a precisar dele — não apagar.
//!
//! TODO (verificado contra o `radio-core` real 0.1.0 com `cargo check`
//! em 08/12/2026): as assinaturas reais do core são
//! - `validate_ecad_record(&EcadRecord) -> Vec<String>` (lista de erros;
//!   vazia = válido — NÃO devolve `Result`)
//! - `to_exp_line(&EcadRecord) -> Result<String, String>` (devolve
//!   sempre `Err` até o layout `.exp` ser confirmado com o ECAD —
//!   é de propósito, ver `radio_core::ecad`)
//! - `hash_file(impl AsRef<Path>) -> io::Result<(String, String)>`,
//!   em que o par é `(sha256, md5)`
//! - `EcadRecord` só tem `title: String`, `artist: String`,
//!   `duration_ms: u64` e `album: Option<String>` — NÃO tem
//!   `data_hora`, `codigo`, `genero`, `duracao_segundos` nem `sha256`.
//!   Por isso este ficheiro define `EntradaEcad` (o formato que a UI
//!   envia, com os campos em português) e converte para o
//!   `EcadRecord` do core em `para_ecad_record` — a UI não muda.
//!
//! # A gravação é prova
//!
//! O Record It! NÃO permite editar a gravação (guia §6.5). Não existe
//! — nem pode vir a existir neste módulo — nenhum comando de corte,
//! apagamento de trecho ou reescrita de um ficheiro de gravação.
//! Cada ficheiro de gravação regista o seu SHA-256 no fecho, para
//! detetar adulteração posterior.

use radio_core::ecad::{to_exp_line, validate_ecad_record, EcadRecord};
use radio_core::play_log::PlayLog;
use radio_core::relatorio::{
    relatorio_auditoria_csv, relatorio_ecad_csv, relatorio_musicas, relatorio_spots,
};
use radio_core::track::hash_file;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

pub mod arquivo;
pub mod captura;

use arquivo::{
    bytes_por_dia, bytes_por_hora, compactar_base_dados, corte_valido_minutos, espaco_livre_bytes,
    formatar_gb, formatar_mb, indexar_gravacoes, inicio_do_nome, limpar_gravacoes_antigas,
    listar_ficheiros_audio, ResultadoCompactacao, ResultadoLimpeza,
};
use captura::{Captura, ConfigCaptura};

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

/// Uma entrada de relatório ECAD tal como a UI a envia (campos em
/// português, espelha `EcadRecord` em `src/lib/api.ts`).
///
/// O `radio_core::ecad::EcadRecord` só tem `title`, `artist`,
/// `duration_ms` e `album` — a conversão faz-se em
/// `para_ecad_record` (duração em segundos → milissegundos).
#[derive(Debug, Clone, Deserialize)]
pub struct EntradaEcad {
    pub data_hora: String,
    pub titulo: String,
    pub artista: String,
    pub album: String,
    pub genero: String,
    pub duracao_segundos: u64,
    pub codigo: String,
    pub sha256: String,
}

/// Converte uma entrada da UI para o `EcadRecord` do `radio-core`.
fn para_ecad_record(e: &EntradaEcad) -> EcadRecord {
    EcadRecord {
        title: e.titulo.clone(),
        artist: e.artista.clone(),
        duration_ms: e.duracao_segundos.saturating_mul(1000),
        album: if e.album.trim().is_empty() {
            None
        } else {
            Some(e.album.clone())
        },
    }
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

/// Estado de uma sessão de gravação em curso (captura real, ver
/// `captura.rs`). A sessão guarda a configuração validada e a
/// captura (thread dona do stream de entrada + Gravador do core).
struct SessaoGravacao {
    config: ConfigGravacao,
    /// Início da sessão, em segundos desde a época Unix (UTC).
    inicio_epoch_s: u64,
    ficheiro_atual: String,
}

struct EstadoApp {
    sessao: Mutex<Option<SessaoGravacao>>,
    captura: Mutex<Captura>,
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
fn nome_ficheiro_gravacao(inicio_epoch_s: u64, fonte: &str, formato: &str) -> String {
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

/// Gera o relatório `.exp` a partir dos registos de execução.
///
/// **EM PAUSA — não é oferecido na UI (decisão da emissora,
/// 08/12/2026).** O comando fica guardado para o dia em que a
/// emissora voltar a precisar dele; o relatório de auditoria é o
/// CSV simples (`relatorio_auditoria_csv_do_log`). Cada registo é
/// validado com `validate_ecad_record` e cada linha é gerada com
/// `to_exp_line` (radio-core). Se QUALQUER registo falhar na
/// validação, o relatório NÃO é emitido.
#[tauri::command]
fn gerar_relatorio_ecad(entradas: Vec<EntradaEcad>) -> Result<String, String> {
    let mut linhas: Vec<String> = Vec::with_capacity(entradas.len());
    for (i, entrada) in entradas.iter().enumerate() {
        let registo = para_ecad_record(entrada);
        let erros = validate_ecad_record(&registo);
        if !erros.is_empty() {
            return Err(format!(
                "Registo {} inválido para o ECAD: {}",
                i + 1,
                erros.join(" ")
            ));
        }
        let linha = to_exp_line(&registo)
            .map_err(|e| format!("Registo {}: falha ao gerar a linha .exp: {e}", i + 1))?;
        linhas.push(linha);
    }
    Ok(linhas.join("\n"))
}

/// Gera o mesmo relatório em CSV, para conferência na planilha.
/// (CSV gerado localmente, em Rust puro — não passa pelo layout `.exp`.)
#[tauri::command]
fn gerar_relatorio_csv(entradas: Vec<EntradaEcad>) -> Result<String, String> {
    let mut saida =
        String::from("data_hora,codigo,titulo,artista,album,genero,duracao_segundos,sha256\n");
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
    let entradas =
        fs::read_dir(dir).map_err(|e| format!("Não foi possível ler a pasta {pasta}: {e}"))?;
    let mut lista: Vec<GravacaoInfo> = Vec::new();
    for entrada in entradas {
        let entrada = entrada.map_err(|e| format!("Erro ao ler a pasta {pasta}: {e}"))?;
        let caminho = entrada.path();
        let eh_audio = caminho
            .extension()
            .and_then(|ext| ext.to_str())
            .map(|ext| {
                matches!(
                    ext.to_ascii_lowercase().as_str(),
                    "mp3" | "aac" | "opus" | "m4a" | "wav"
                )
            })
            .unwrap_or(false);
        if !caminho.is_file() || !eh_audio {
            continue;
        }
        let meta = fs::metadata(&caminho).map_err(|e| {
            format!(
                "Não foi possível ler os metadados de {}: {e}",
                caminho.display()
            )
        })?;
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

/// Dispositivos de entrada disponíveis (nomes do cpal). No Linux,
/// os monitores do PipeWire/PulseAudio aparecem como "Monitor of …".
#[tauri::command]
fn dispositivos_entrada() -> Vec<String> {
    captura::dispositivos_entrada()
}

/// Inicia a gravação a partir de um dispositivo de entrada do SO.
///
/// A captura é real (ver `captura.rs`): a thread de captura é dona
/// do stream de entrada do cpal e escreve no `Gravador` do
/// radio-core (WAV PCM 16-bit, com SHA-256 no fecho de cada
/// segmento). O formato configurado (`mp3`/`aac`/`opus`) é o formato
/// de entrega: cada segmento fechado é convertido com o `ffmpeg`
/// quando ele existe; o WAV original fica sempre guardado, como
/// prova.
///
/// A fonte "mix_interno"/"ambas" é recusada aqui: o mix bus interno
/// grava-se no Play It! (`motor_gravar_mix`) — o Record It! grava a
/// prova a partir do loopback/monitor do SO. No Windows, o loopback
/// WASAPI não é exposto pelo cpal: se não houver dispositivo de
/// entrada, o comando devolve o erro com essa explicação.
#[tauri::command]
fn iniciar_gravacao(
    config: ConfigGravacao,
    dispositivo: Option<String>,
    estado: tauri::State<EstadoApp>,
) -> Result<String, String> {
    iniciar_sessao(config, dispositivo, &estado)
}

/// Lógica de `iniciar_gravacao` sem o invólucro Tauri (para os testes).
fn iniciar_sessao(
    config: ConfigGravacao,
    dispositivo: Option<String>,
    estado: &EstadoApp,
) -> Result<String, String> {
    if !matches!(
        config.fonte.as_str(),
        "mix_interno" | "loopback" | "ambas" | "entrada"
    ) {
        return Err(format!("Fonte desconhecida: {}", config.fonte));
    }
    if !matches!(config.formato.as_str(), "wav" | "mp3" | "aac" | "opus") {
        return Err(format!("Formato desconhecido: {}", config.formato));
    }
    if !matches!(config.bitrate_kbps, 32 | 64 | 96 | 128 | 192 | 320) {
        return Err(format!("Bitrate inválido: {} kbps", config.bitrate_kbps));
    }
    if !corte_valido_minutos(config.corte_minutos) {
        return Err(format!(
            "Corte inválido: {} minutos (permitidos: 1, 5, 15, 30, 60 min e 2, 4, 8, 12, 24 h)",
            config.corte_minutos
        ));
    }
    if config.retencao_dias == 0 {
        return Err("A retenção tem de ser de pelo menos 1 dia.".to_string());
    }
    // A pasta base tem de existir ou poder ser criada.
    let pasta_base = Path::new(&config.pasta);
    if let Err(e) = fs::create_dir_all(pasta_base) {
        return Err(format!(
            "Não foi possível criar a pasta de gravações {}: {e}",
            pasta_base.display()
        ));
    }

    // Limpeza automática ao iniciar: apaga as gravações mais
    // antigas que a retenção (nunca o segmento que vai começar).
    // É "best-effort": se falhar, a gravação arranca na mesma e o
    // aviso vai na mensagem de início.
    let limpeza = limpar_gravacoes_antigas(pasta_base, config.retencao_dias, None);

    let mut sessao = estado
        .sessao
        .lock()
        .map_err(|_| "Estado da gravação bloqueado.".to_string())?;
    if sessao.is_some() {
        return Err("Já existe uma gravação em curso. Pare-a antes de iniciar outra.".to_string());
    }

    let inicio = agora_epoch_s();
    let ficheiro = nome_ficheiro_gravacao(inicio, &config.fonte, "wav");
    let pasta_dia = caminho_gravacoes_do_dia(&config, inicio);
    let config_captura = ConfigCaptura {
        fonte: config.fonte.clone(),
        dispositivo,
        formato: config.formato.clone(),
        bitrate_kbps: config.bitrate_kbps,
        corte_ms: (config.corte_minutos as u64).saturating_mul(60_000),
        pasta: PathBuf::from(&config.pasta),
    };
    let resumo = {
        let mut captura = estado
            .captura
            .lock()
            .map_err(|_| "Captura bloqueada.".to_string())?;
        captura.iniciar(config_captura)?
    };
    *sessao = Some(SessaoGravacao {
        config: config.clone(),
        inicio_epoch_s: inicio,
        ficheiro_atual: ficheiro.clone(),
    });

    let texto_limpeza = match &limpeza {
        Ok(r) if r.apagados > 0 => format!(
            "\nLimpeza automática: {} ficheiro(s) antigo(s) apagado(s) ({} libertados, retenção de {} dias).",
            r.apagados,
            formatar_mb(r.bytes_libertados),
            config.retencao_dias
        ),
        Ok(_) => String::new(),
        Err(e) => format!("\nAviso: a limpeza automática falhou ({e}) — a gravação arrancou na mesma."),
    };

    Ok(format!(
        "Gravação iniciada: {resumo}\n\
         Fonte: {fonte} | Formato de entrega: {formato} {bitrate} kbps | Corte: {corte} min | Retenção: {retencao} dias\n\
         Primeiro ficheiro (previsto): {pasta}/{ficheiro}\n\
         O ficheiro de prova é sempre WAV (com SHA-256 no fecho); o formato de entrega é uma conversão do WAV, via ffmpeg.{texto_limpeza}",
        fonte = config.fonte,
        formato = config.formato,
        bitrate = config.bitrate_kbps,
        corte = config.corte_minutos,
        retencao = config.retencao_dias,
        pasta = pasta_dia.to_string_lossy(),
        ficheiro = ficheiro,
    ))
}

/// Para a gravação, fecha o segmento atual (com SHA-256) e devolve
/// o resumo da sessão: segmentos gravados e ficheiros convertidos.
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
    let (segmentos, convertidos) = {
        let mut captura = estado
            .captura
            .lock()
            .map_err(|_| "Captura bloqueada.".to_string())?;
        let segmentos = captura.parar()?;
        let convertidos = captura.convertidos();
        (segmentos, convertidos)
    };
    // Atualizar o índice das gravações com os segmentos fechados
    // (best-effort: um índice desatualizado não invalida a prova).
    let _ = indexar_gravacoes(Path::new(&s.config.pasta));
    let mut resumo = format!(
        "Gravação parada.\nFonte: {} | Formato de entrega: {}\nFicheiro (previsto): {}\nDuração registada: {} s\nSegmentos fechados (WAV, com SHA-256): {}",
        s.config.fonte,
        s.config.formato,
        s.ficheiro_atual,
        duracao_s,
        segmentos.len()
    );
    for seg in &segmentos {
        resumo.push_str(&format!(
            "\n- {} ({} ms, sha256 {})",
            seg.caminho.display(),
            seg.duracao_ms,
            seg.sha256
        ));
    }
    if !convertidos.is_empty() {
        resumo.push_str("\nFicheiros convertidos (entrega):");
        for caminho in &convertidos {
            resumo.push_str(&format!("\n- {}", caminho.display()));
        }
    }
    Ok(resumo)
}

// ─── Arquivo: estimativas, limpeza, índice e compactação ─────────────

/// Estimativa de tamanho para um bitrate: bytes por hora e por dia
/// do ficheiro de entrega, e do ficheiro de prova WAV (1411 kbps).
/// Cálculo: bitrate × 3600 s / 8 (bytes por hora).
#[tauri::command]
fn estimativa_tamanho(bitrate_kbps: u32) -> Result<String, String> {
    if !matches!(bitrate_kbps, 32 | 64 | 96 | 128 | 192 | 320) {
        return Err(format!("Bitrate inválido: {bitrate_kbps} kbps"));
    }
    Ok(format!(
        "Entrega ({bitrate} kbps): {por_hora}/hora · {por_dia}/dia. \
         Prova WAV (~1411 kbps): {wav_hora}/hora · {wav_dia}/dia.",
        bitrate = bitrate_kbps,
        por_hora = formatar_mb(bytes_por_hora(bitrate_kbps)),
        por_dia = formatar_gb(bytes_por_dia(bitrate_kbps)),
        wav_hora = formatar_mb(bytes_por_hora(arquivo::BITRATE_WAV_PROVA_KBPS)),
        wav_dia = formatar_gb(bytes_por_dia(arquivo::BITRATE_WAV_PROVA_KBPS)),
    ))
}

/// Informação sobre o diretório das gravações: se existe (ou pode
/// ser criado), espaço livre no disco e estimativa de consumo por
/// dia ao bitrate escolhido.
#[tauri::command]
fn info_diretorio(pasta: String, bitrate_kbps: u32) -> Result<String, String> {
    let caminho = Path::new(&pasta);
    let existe = caminho.exists();
    if !existe {
        fs::create_dir_all(caminho)
            .map_err(|e| format!("Não foi possível criar a pasta {pasta}: {e}"))?;
    }
    let livre = espaco_livre_bytes(caminho);
    let livre_txt = livre
        .map(|b| {
            if b >= 1_000_000_000 {
                formatar_gb(b)
            } else {
                formatar_mb(b)
            }
        })
        .unwrap_or_else(|| "não foi possível determinar".to_string());
    Ok(format!(
        "Pasta: {pasta} ({}). Espaço livre no disco: {livre_txt}. \
         Consumo estimado a {bitrate} kbps: {dia}/dia (entrega) + {wav}/dia (prova WAV).",
        if existe { "já existe" } else { "criada agora" },
        livre_txt = livre_txt,
        bitrate = bitrate_kbps,
        dia = formatar_gb(bytes_por_dia(bitrate_kbps)),
        wav = formatar_gb(bytes_por_dia(arquivo::BITRATE_WAV_PROVA_KBPS)),
    ))
}

/// Limpeza automática das gravações antigas, a pedido do operador
/// (a mesma limpeza corre sozinha ao iniciar a gravação). Apaga os
/// ficheiros de áudio mais antigos que a retenção (em dias) e nunca
/// apaga o segmento em gravação (`proteger`, quando indicado).
/// Devolve quantos ficheiros e quantos MB foram removidos.
#[tauri::command]
fn limpar_gravacoes_antigas_cmd(
    pasta: String,
    retencao_dias: u32,
    proteger: Option<String>,
    estado: tauri::State<EstadoApp>,
) -> Result<String, String> {
    let caminho = Path::new(&pasta);
    let proteger_caminho = proteger.as_deref().map(PathBuf::from);
    // Nunca apagar o ficheiro da sessão em curso, mesmo sem o
    // operador o indicar: procurar o nome do ficheiro atual da
    // sessão dentro da pasta de gravações.
    let proteger_sessao = estado.sessao.lock().ok().and_then(|s| {
        s.as_ref().and_then(|sess| {
            listar_ficheiros_audio(caminho).into_iter().find(|c| {
                c.file_name()
                    .map(|n| n.to_string_lossy() == sess.ficheiro_atual)
                    .unwrap_or(false)
            })
        })
    });
    let proteger_final = proteger_caminho.or(proteger_sessao);
    let r: ResultadoLimpeza =
        limpar_gravacoes_antigas(caminho, retencao_dias, proteger_final.as_deref())?;
    Ok(format!(
        "Limpeza concluída: {} ficheiro(s) apagado(s), {} libertados; {} ficheiro(s) mantido(s) (retenção de {} dias). A limpeza apaga ficheiros inteiros — nunca edita uma gravação.",
        r.apagados,
        formatar_mb(r.bytes_libertados),
        r.mantidos,
        retencao_dias
    ))
}

/// Compacta a base de índice das gravações (`radio.db`): corre
/// `VACUUM` + `ANALYZE` e devolve o tamanho antes e depois.
#[tauri::command]
fn compactar_base_dados_cmd(pasta: String) -> Result<String, String> {
    let r: ResultadoCompactacao = compactar_base_dados(Path::new(&pasta))?;
    let economia = r.antes_bytes.saturating_sub(r.depois_bytes);
    Ok(format!(
        "Base de dados compactada: {} — antes: {}, depois: {} ({} poupados).",
        r.base_dados,
        formatar_mb(r.antes_bytes),
        formatar_mb(r.depois_bytes),
        formatar_mb(economia)
    ))
}

/// Lista as gravações de uma pasta base, recursivamente (inclui as
/// pastas por dia), ordenadas por nome.
#[tauri::command]
fn listar_gravacoes_recursivo(pasta: String) -> Result<Vec<GravacaoInfo>, String> {
    let mut lista: Vec<GravacaoInfo> = Vec::new();
    for caminho in listar_ficheiros_audio(Path::new(&pasta)) {
        let meta = fs::metadata(&caminho).map_err(|e| {
            format!(
                "Não foi possível ler os metadados de {}: {e}",
                caminho.display()
            )
        })?;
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
    Ok(lista)
}

/// Exporta a lista de gravações de uma pasta base em CSV
/// (nome, caminho, início, tamanho, modificado).
#[tauri::command]
fn exportar_gravacoes_csv(pasta: String) -> Result<String, String> {
    let mut saida = String::from("nome,caminho,inicio,tamanho_bytes,modificado_em\n");
    for caminho in listar_ficheiros_audio(Path::new(&pasta)) {
        let nome = caminho
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let inicio = inicio_do_nome(&nome).unwrap_or_default();
        let meta = fs::metadata(&caminho).map_err(|e| {
            format!(
                "Não foi possível ler os metadados de {}: {e}",
                caminho.display()
            )
        })?;
        let modificado = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| iso_de_epoch(d.as_secs()))
            .unwrap_or_default();
        saida.push_str(&format!(
            "{},{},{},{},{}\n",
            csv_campo(&nome),
            csv_campo(&caminho.to_string_lossy()),
            csv_campo(&inicio),
            meta.len(),
            csv_campo(&modificado),
        ));
    }
    Ok(saida)
}

// ─── Relatórios a partir do log de execução do Play It! ────────────────
// O relatório nasce do log de execução (fonte da verdade), cruzado
// com o cadastro (ID3 guardada no cadastro + SHA-256). Nesta fatia,
// o cadastro é vazio (o índice do acervo chega com o Registrar):
// o relatório usa os títulos/artistas/SHA-256 do próprio log e
// assinala "sem cadastro" quando não há cadastro para cruzar. A
// divergência "ficheiro alterado desde o cadastro" só aparece
// quando há cadastro — ver `radio_core::relatorio`.

/// Lê o log de execução do Play It! em CSV (`motor_log_csv`).
fn log_do_csv(log_csv: &str) -> Result<PlayLog, String> {
    PlayLog::from_csv(log_csv)
}

/// Relatório de músicas executadas em CSV, a partir do log.
/// Formato próprio e documentado (uma linha por veiculação).
#[tauri::command]
fn relatorio_musicas_do_log(log_csv: String) -> Result<String, String> {
    let log = log_do_csv(&log_csv)?;
    let linhas = relatorio_musicas(&log, &[]);
    let mut saida = String::from(
        "started_at,codigo,titulo,artista,duracao_ms,sha256_quando_tocou,sha256_cadastro,divergencia\n",
    );
    for l in linhas {
        saida.push_str(&format!(
            "{},{},{},{},{},{},{},{}\n",
            csv_campo(&l.started_at),
            csv_campo(&l.codigo.unwrap_or_default()),
            csv_campo(&l.titulo),
            csv_campo(&l.artista),
            l.duracao_ms.map(|d| d.to_string()).unwrap_or_default(),
            csv_campo(&l.sha256_quando_tocou.unwrap_or_default()),
            csv_campo(&l.sha256_cadastro.unwrap_or_default()),
            csv_campo(&l.divergencia.unwrap_or_default()),
        ));
    }
    Ok(saida)
}

/// Relatório de spots executados (comprovante de anunciante) em CSV,
/// a partir do log.
#[tauri::command]
fn relatorio_spots_do_log(log_csv: String) -> Result<String, String> {
    let log = log_do_csv(&log_csv)?;
    let linhas = relatorio_spots(&log, &[]);
    let mut saida =
        String::from("started_at,codigo,titulo,duracao_ms,sha256_quando_tocou,divergencia\n");
    for l in linhas {
        saida.push_str(&format!(
            "{},{},{},{},{},{}\n",
            csv_campo(&l.started_at),
            csv_campo(&l.codigo.unwrap_or_default()),
            csv_campo(&l.titulo),
            l.duracao_ms.map(|d| d.to_string()).unwrap_or_default(),
            csv_campo(&l.sha256_quando_tocou.unwrap_or_default()),
            csv_campo(&l.divergencia.unwrap_or_default()),
        ));
    }
    Ok(saida)
}

/// Relatório de músicas por execução em CSV (formato próprio
/// documentado), a partir do log.
#[tauri::command]
fn relatorio_ecad_csv_do_log(log_csv: String) -> Result<String, String> {
    let log = log_do_csv(&log_csv)?;
    Ok(relatorio_ecad_csv(&log, &[]))
}

/// Relatório de auditoria agregado por ficheiro em CSV, a partir do
/// log. Uma linha por ficheiro que foi ao ar, com nome do ficheiro,
/// título/artista (ID3 do cadastro), código, número de veiculações,
/// primeira e última veiculação e a lista de horários. É o relatório
/// de auditoria da emissora (decisão de 08/12/2026).
#[tauri::command]
fn relatorio_auditoria_csv_do_log(log_csv: String) -> Result<String, String> {
    let log = log_do_csv(&log_csv)?;
    Ok(relatorio_auditoria_csv(&log, &[]))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(EstadoApp {
            sessao: Mutex::new(None),
            captura: Mutex::new(Captura::novo()),
        })
        .invoke_handler(tauri::generate_handler![
            gerar_relatorio_ecad,
            gerar_relatorio_csv,
            gerar_comprovante_csv,
            calcular_hash,
            listar_gravacoes,
            listar_gravacoes_recursivo,
            exportar_gravacoes_csv,
            estimativa_tamanho,
            info_diretorio,
            limpar_gravacoes_antigas_cmd,
            compactar_base_dados_cmd,
            dispositivos_entrada,
            iniciar_gravacao,
            parar_gravacao,
            relatorio_musicas_do_log,
            relatorio_spots_do_log,
            relatorio_ecad_csv_do_log,
            relatorio_auditoria_csv_do_log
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
        // 2026-12-08T06:00:00Z = 1796709600 segundos desde a época.
        assert_eq!(civil_de_epoch(1_796_709_600), (2026, 12, 8, 6, 0, 0));
    }

    #[test]
    fn nome_ficheiro_gravacao_formato_do_guia() {
        assert_eq!(
            nome_ficheiro_gravacao(1_796_709_600, "mix_interno", "mp3"),
            "2026-12-08_06-00-00_mix.mp3"
        );
        assert_eq!(
            nome_ficheiro_gravacao(1_796_709_600, "loopback", "aac"),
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
        assert!(csv
            .starts_with("data_hora,codigo,titulo,artista,album,genero,duracao_segundos,sha256\n"));
        assert_eq!(csv.lines().count(), 1);
    }

    #[test]
    fn gerar_relatorio_ecad_vazio_e_ok() {
        let exp = gerar_relatorio_ecad(Vec::new()).expect(".exp vazio");
        assert_eq!(exp, "");
    }

    #[test]
    fn listar_gravacoes_pasta_inexistente_devolve_vazio() {
        let lista =
            listar_gravacoes("pasta-que-nao-existe-12345".to_string()).expect("pasta inexistente");
        assert!(lista.is_empty());
    }

    #[test]
    fn relatorio_musicas_do_log_a_partir_do_csv_do_play_it() {
        // Log tal como o Play It! o devolve (motor_log_csv).
        let csv = "started_at,ended_at,track_code,title_snapshot,artist_snapshot,sha256_snapshot,item_type,origin,operator,aired,cut_reason\n\
                   2026-12-08T06:05:00-03:00,2026-12-08T06:08:00-03:00,1234,Musica FM,Artista X,,musica,programado,operador,true,\n\
                   2026-12-08T06:08:00-03:00,2026-12-08T06:08:30-03:00,55,Spot 0055,,,comercial,programado,operador,true,\n\
                   2026-12-08T06:09:00-03:00,,99,Spot em falta,,,comercial,programado,operador,false,ficheiro em falta\n";
        let musicas = relatorio_musicas_do_log(csv.to_string()).expect("relatório de músicas");
        assert!(musicas.contains("Musica FM"));
        assert!(musicas.contains("1234"));
        // O spot não entra no relatório de músicas.
        assert!(!musicas.contains("Spot 0055"));
        let spots = relatorio_spots_do_log(csv.to_string()).expect("relatório de spots");
        assert!(spots.contains("Spot 0055"));
        // O spot em falta (aired=false) não entra no comprovante.
        assert!(!spots.contains("Spot em falta"));
        let ecad = relatorio_ecad_csv_do_log(csv.to_string()).expect("relatório ECAD CSV");
        assert!(ecad.contains("Musica FM"));
    }

    #[test]
    fn relatorio_do_log_com_csv_invalido_da_erro() {
        let erro = relatorio_musicas_do_log("isto não é um CSV do log".to_string())
            .expect_err("CSV inválido devia falhar");
        assert!(!erro.is_empty());
    }

    #[test]
    fn iniciar_gravacao_mix_interno_aponta_para_o_play_it() {
        let estado = EstadoApp {
            sessao: Mutex::new(None),
            captura: Mutex::new(Captura::novo()),
        };
        let config = ConfigGravacao {
            fonte: "mix_interno".to_string(),
            formato: "mp3".to_string(),
            bitrate_kbps: 128,
            corte_minutos: 60,
            pasta: "Gravacoes".to_string(),
            retencao_dias: 90,
        };
        let erro = iniciar_sessao(config, None, &estado)
            .expect_err("mix_interno devia ser recusado no Record It!");
        assert!(erro.contains("Play It!"));
    }

    #[test]
    fn iniciar_gravacao_corte_2_min_recusado_e_1_min_aceite_na_validacao() {
        let estado = EstadoApp {
            sessao: Mutex::new(None),
            captura: Mutex::new(Captura::novo()),
        };
        let base = ConfigGravacao {
            fonte: "loopback".to_string(),
            formato: "mp3".to_string(),
            bitrate_kbps: 128,
            corte_minutos: 2,
            pasta: std::env::temp_dir()
                .join("record_it_teste_corte")
                .to_string_lossy()
                .into_owned(),
            retencao_dias: 90,
        };
        let erro =
            iniciar_sessao(base, None, &estado).expect_err("corte de 2 min devia ser recusado");
        assert!(erro.contains("Corte inválido"), "erro: {erro}");
        // No Windows, não arrancar a captura real com loopback: num
        // runner sem placa de som o WASAPI derruba o processo de
        // testes com STATUS_ACCESS_VIOLATION (runs #5 e #6 do CI).
        // A aceitação do corte de 1 min é verificada directamente na
        // função de validação; o arranque real com loopback é coberto
        // no Linux.
        #[cfg(target_os = "windows")]
        {
            assert!(corte_valido_minutos(1));
            let _ = fs::remove_dir_all(std::env::temp_dir().join("record_it_teste_corte"));
            return;
        }
        // Corte de 1 min passa a validação (falha depois, sem
        // dispositivo de entrada neste VM — o erro já não é de corte).
        let estado2 = EstadoApp {
            sessao: Mutex::new(None),
            captura: Mutex::new(Captura::novo()),
        };
        let config1 = ConfigGravacao {
            fonte: "loopback".to_string(),
            formato: "mp3".to_string(),
            bitrate_kbps: 128,
            corte_minutos: 1,
            pasta: std::env::temp_dir()
                .join("record_it_teste_corte1")
                .to_string_lossy()
                .into_owned(),
            retencao_dias: 90,
        };
        let erro1 = iniciar_sessao(config1, None, &estado2)
            .expect_err("sem dispositivo, a captura devia falhar");
        assert!(!erro1.contains("Corte inválido"), "erro: {erro1}");
        let _ = fs::remove_dir_all(std::env::temp_dir().join("record_it_teste_corte"));
        let _ = fs::remove_dir_all(std::env::temp_dir().join("record_it_teste_corte1"));
    }

    #[test]
    fn converter_segmento_sem_ffmpeg_ou_formato_invalido_devolve_none() {
        assert!(
            captura::converter_segmento(Path::new("/tmp/nao-existe.wav"), "flac", 128).is_none()
        );
    }

    #[test]
    fn listar_gravacoes_so_lista_audio() {
        let dir = std::env::temp_dir().join("record_it_teste_listar");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("criar pasta de teste");
        fs::write(dir.join("2026-12-08_06-00-00_mix.mp3"), b"fake").unwrap();
        fs::write(dir.join("notas.txt"), b"nao e audio").unwrap();
        let lista =
            listar_gravacoes(dir.to_string_lossy().into_owned()).expect("listar pasta de teste");
        assert_eq!(lista.len(), 1);
        assert_eq!(lista[0].nome, "2026-12-08_06-00-00_mix.mp3");
        assert_eq!(lista[0].tamanho_bytes, 4);
        let _ = fs::remove_dir_all(&dir);
    }
}

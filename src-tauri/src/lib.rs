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
//! - `relatorio::relatorio_auditoria_csv` — relatório de auditoria
//!   agregado por ficheiro, em CSV (o relatório de auditoria da
//!   emissora desde 08/12/2026).
//!
//! **Exportação `.exp` em pausa (decisão da emissora, 08/12/2026):**
//! o relatório de auditoria é o CSV simples; a exportação `.exp`
//! não é oferecida na UI nem nas docs de entrega. O comando
//! `gerar_relatorio_ecad` foi REMOVIDO da API (AU-M26, 08/12/2026)
//! — o código do `radio-core` (`ecad.rs`, `to_exp_line` a devolver
//! `Err` de propósito) fica guardado para o dia em que a emissora
//! voltar a precisar dele; nessa altura o comando volta a ser
//! exposto aqui.
//!
//! # A gravação é prova
//!
//! O Record It! NÃO permite editar a gravação (guia §6.5). Não existe
//! — nem pode vir a existir neste módulo — nenhum comando de corte,
//! apagamento de trecho ou reescrita de um ficheiro de gravação.
//! Cada ficheiro de gravação regista o seu SHA-256 no fecho, para
//! detetar adulteração posterior.

use radio_core::operadores::{
    pode, BancoOperadores, NivelOperador, Permissao, Sessao, NOME_FICHEIRO_BANCO,
};
use radio_core::play_log::PlayLog;
use radio_core::relatorio::{
    relatorio_auditoria_csv, relatorio_ecad_csv, relatorio_musicas, relatorio_spots,
};
use radio_core::track::hash_file;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tauri::Manager;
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
    /// Data/hora da última modificação, em ISO 8601 na hora da
    /// emissora (-03:00), ex.: "2026-12-08T06:00:00-03:00".
    pub modificado_em: String,
}

/// Configuração de uma sessão de gravação (guia §6.2).
#[derive(Debug, Clone, Deserialize)]
pub struct ConfigGravacao {
    /// "loopback" (só no Linux — no Windows é recusado, DOC-C1) |
    /// "entrada" | "mix_interno" | "ambas" (estas duas últimas são
    /// recusadas: o mix grava-se no Play It!)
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
/// português). Usada só pelo relatório em CSV (`gerar_relatorio_csv`):
/// a exportação `.exp` está em pausa e o comando foi removido da API
/// (AU-M26) — estes campos NÃO são convertidos para o `EcadRecord`
/// do radio-core nesta fatia.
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
    banco: Mutex<BancoOperadores>,
    sessao_operador: Mutex<Option<Sessao>>,
}

impl EstadoApp {
    /// Estado de teste, com banco de operadores em memória (Admin
    /// inicial `admin` / `admin123`, com troca obrigatória).
    #[cfg(test)]
    fn em_memoria() -> EstadoApp {
        EstadoApp {
            sessao: Mutex::new(None),
            captura: Mutex::new(Captura::novo()),
            banco: Mutex::new(BancoOperadores::abrir_em_memoria().expect("banco em memória")),
            sessao_operador: Mutex::new(None),
        }
    }
}

// ─── Login de operadores (item 0.4, AU-C3/AU-A1/AU-M12/AU-M41) ────────
// A app arranca em modo "sem operador": sem sessão, funciona como
// Visitante (só leitura — relatórios e Arquivo). A sessão vive só em
// memória — NÃO persiste entre arranques: o login é feito a cada
// arranque. O banco de operadores (`operadores.db`, SQLite via
// radio-core) fica na pasta de configuração da app; cada programa
// tem o seu banco (ver `decisoes-execucao.md`). O hash da senha
// nunca sai do backend: a UI só recebe nome, nível e os sinalizadores.
// A gestão de operadores (criar/desativar/repor senha) vive no
// Make It! (vista de administração, só Admin).

/// A sessão, tal como a UI a vê (sem hash — o hash nunca sai do backend).
#[derive(Debug, Clone, Serialize)]
pub struct SessaoInfo {
    pub nome: String,
    pub nivel: String,
    pub trocar_senha: bool,
}

impl SessaoInfo {
    fn da(sessao: &Sessao) -> SessaoInfo {
        SessaoInfo {
            nome: sessao.operador.nome.clone(),
            nivel: sessao.operador.nivel.como_texto().to_string(),
            trocar_senha: sessao.operador.trocar_senha,
        }
    }
}

/// Um operador na lista de login (só ativos; sem hash).
#[derive(Debug, Clone, Serialize)]
pub struct OperadorLogin {
    pub nome: String,
    pub nivel: String,
}

/// Exige uma sessão com permissão para a ação; devolve a sessão.
/// Sem sessão, a mensagem explica o modo Visitante; com sessão sem
/// permissão, diz quem é o operador e o que falta.
/// M1: com `trocar_senha = true` (ex.: primeiro login do Admin com a
/// senha temporária), TODAS as ações são recusadas — só a troca da
/// própria senha (que não passa por aqui) e sair são permitidas.
fn exigir_permissao(
    estado: &EstadoApp,
    permissao: Permissao,
    acao: &str,
) -> Result<Sessao, String> {
    let sessao = estado
        .sessao_operador
        .lock()
        .map_err(|_| "Estado da sessão bloqueado.".to_string())?;
    match sessao.as_ref() {
        None => Err(format!(
            "Sem sessão: inicie sessão como Operador ou Admin para {acao} — \
             sem login, o Record It! funciona só em leitura (Visitante)."
        )),
        Some(s) if s.operador.trocar_senha => Err(format!(
            "O operador \"{}\" tem de trocar a senha temporária antes de operar — \
             troque a senha no painel de login. Nenhuma outra ação é permitida.",
            s.operador.nome
        )),
        Some(s) if pode(s, permissao) => Ok(s.clone()),
        Some(s) => Err(format!(
            "O operador \"{}\" ({}) não tem permissão para {acao} — só o Operador ou o Admin podem.",
            s.operador.nome,
            s.operador.nivel.como_texto()
        )),
    }
}

/// Exige sessão de Operador ou Admin (recusa Visitante e sem sessão).
///
/// Divergência documentada (ver `decisoes-execucao.md`): a tabela §2
/// dá a limpeza/compactação/configuração de gravação só ao Admin
/// (ações 27 e 29), mas o item 0.4 do plano de execução pede
/// "Operador ou Admin" para limpeza, compactação e configurações no
/// Record It! — vale o plano até o Roberto confirmar.
/// M1: como `exigir_permissao` — com `trocar_senha = true`, tudo é
/// recusado excepto a troca da própria senha (que não passa por aqui).
fn exigir_operador_ou_admin(estado: &EstadoApp, acao: &str) -> Result<Sessao, String> {
    let sessao = estado
        .sessao_operador
        .lock()
        .map_err(|_| "Estado da sessão bloqueado.".to_string())?;
    match sessao.as_ref() {
        None => Err(format!(
            "Sem sessão: inicie sessão como Operador ou Admin para {acao} — \
             sem login, o Record It! funciona só em leitura (Visitante)."
        )),
        Some(s) if s.operador.trocar_senha => Err(format!(
            "O operador \"{}\" tem de trocar a senha temporária antes de operar — \
             troque a senha no painel de login. Nenhuma outra ação é permitida.",
            s.operador.nome
        )),
        Some(s) if s.operador.nivel != NivelOperador::Visitante => Ok(s.clone()),
        Some(s) => Err(format!(
            "O operador \"{}\" (Visitante) não tem permissão para {acao} — só o Operador ou o Admin podem.",
            s.operador.nome
        )),
    }
}

/// Operadores ativos para a lista da tela de login (nome + nível).
#[tauri::command]
fn listar_operadores_login(estado: tauri::State<EstadoApp>) -> Result<Vec<OperadorLogin>, String> {
    listar_operadores_login_interno(&estado)
}

fn listar_operadores_login_interno(estado: &EstadoApp) -> Result<Vec<OperadorLogin>, String> {
    let banco = estado
        .banco
        .lock()
        .map_err(|_| "Banco de operadores bloqueado.".to_string())?;
    let lista = banco.listar_operadores()?;
    Ok(lista
        .iter()
        .filter(|op| op.ativo)
        .map(|op| OperadorLogin {
            nome: op.nome.clone(),
            nivel: op.nivel.como_texto().to_string(),
        })
        .collect())
}

/// Autentica um operador e abre a sessão (só em memória — a sessão
/// expira ao fechar o programa). Se `trocar_senha` vier a `true`,
/// a UI tem de forçar a troca antes de deixar operar.
#[tauri::command]
fn iniciar_sessao_operador(
    nome: String,
    senha: String,
    estado: tauri::State<EstadoApp>,
) -> Result<SessaoInfo, String> {
    iniciar_sessao_operador_interno(nome, senha, &estado)
}

fn iniciar_sessao_operador_interno(
    nome: String,
    senha: String,
    estado: &EstadoApp,
) -> Result<SessaoInfo, String> {
    let sessao = {
        let banco = estado
            .banco
            .lock()
            .map_err(|_| "Banco de operadores bloqueado.".to_string())?;
        banco.autenticar(&nome, &senha)?
    };
    let info = SessaoInfo::da(&sessao);
    *estado
        .sessao_operador
        .lock()
        .map_err(|_| "Estado da sessão bloqueado.".to_string())? = Some(sessao);
    Ok(info)
}

/// A sessão atual (`None` = sem operador, modo Visitante).
#[tauri::command]
fn sessao_operador_atual(estado: tauri::State<EstadoApp>) -> Option<SessaoInfo> {
    estado
        .sessao_operador
        .lock()
        .ok()
        .and_then(|s| s.as_ref().map(SessaoInfo::da))
}

/// Termina a sessão (logout): a app volta ao modo Visitante.
#[tauri::command]
fn terminar_sessao_operador(estado: tauri::State<EstadoApp>) {
    if let Ok(mut sessao) = estado.sessao_operador.lock() {
        *sessao = None;
    }
}

/// Altera a própria senha (precisa da senha atual). Só o próprio
/// operador pode alterar a sua senha; para repor a senha de outro
/// operador, o Admin usa a vista de administração do Make It!.
#[tauri::command]
fn alterar_senha_operador(
    nome: String,
    senha_atual: String,
    senha_nova: String,
    estado: tauri::State<EstadoApp>,
) -> Result<SessaoInfo, String> {
    alterar_senha_operador_interno(nome, senha_atual, senha_nova, &estado)
}

fn alterar_senha_operador_interno(
    nome: String,
    senha_atual: String,
    senha_nova: String,
    estado: &EstadoApp,
) -> Result<SessaoInfo, String> {
    let sessao_atual = estado
        .sessao_operador
        .lock()
        .map_err(|_| "Estado da sessão bloqueado.".to_string())?
        .clone()
        .ok_or_else(|| "Sem sessão: inicie sessão para trocar a senha.".to_string())?;
    if sessao_atual.operador.nome != nome {
        return Err("Só pode alterar a sua própria senha.".to_string());
    }
    let banco = estado
        .banco
        .lock()
        .map_err(|_| "Banco de operadores bloqueado.".to_string())?;
    banco.alterar_senha(&nome, &senha_atual, &senha_nova)?;
    let operador = banco
        .buscar(&nome)?
        .ok_or_else(|| format!("Operador não encontrado: \"{nome}\""))?;
    let nova_sessao = Sessao {
        operador,
        inicio: sessao_atual.inicio,
    };
    let info = SessaoInfo::da(&nova_sessao);
    *estado
        .sessao_operador
        .lock()
        .map_err(|_| "Estado da sessão bloqueado.".to_string())? = Some(nova_sessao);
    Ok(info)
}

// ---------------------------------------------------------------------------
// Utilitários (só std — sem dependências extra)
// ---------------------------------------------------------------------------

/// Deslocamento do fuso horário da emissora, em minutos (-03:00).
/// TODAS as datas e horas do Record It! — nomes de ficheiro,
/// pastas de dia, timestamps de relatórios e da UI — usam a hora da
/// emissora, o mesmo relógio do `Gravador` do radio-core
/// (`RelogioSistema`, -03:00). Nunca UTC (AU-A16): o nome previsto
/// em UTC não batia com o nome real gravado, e a proteção do
/// segmento em curso falhava por isso.
const DESLOCAMENTO_EMISSORA_MIN: i64 = -180;

/// Converte segundos desde a época Unix (UTC) em
/// (ano, mês, dia, hora, minuto, segundo) na HORA DA EMISSORA.
///
/// Algoritmo civil-a-partir-de-dias (Howard Hinnant), sem dependência
/// de crate de datas.
fn civil_de_epoch(segundos: u64) -> (u32, u32, u32, u32, u32, u32) {
    civil_de_epoch_deslocado(segundos as i64 + DESLOCAMENTO_EMISSORA_MIN * 60)
}

/// Civil-a-partir-de-dias sobre segundos já deslocados (podem ser
/// negativos, para datas antes de 1970).
fn civil_de_epoch_deslocado(segundos: i64) -> (u32, u32, u32, u32, u32, u32) {
    let dias = segundos.div_euclid(86_400);
    let resto = segundos.rem_euclid(86_400);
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
    format!("{a:04}-{m:02}-{d:02}T{h:02}:{mi:02}:{s:02}-03:00")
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
/// A data/hora é a HORA DA EMISSORA (-03:00), igual à do `Gravador`
/// do radio-core — o nome previsto aqui é o nome real gravado
/// (AU-A16). A fonte é `loopback` ou `entrada` (AU-M23).
fn nome_ficheiro_gravacao(inicio_epoch_s: u64, fonte: &str, formato: &str) -> String {
    let (a, m, d, h, mi, s) = civil_de_epoch(inicio_epoch_s);
    let rotulo_fonte = match fonte {
        "mix_interno" => "mix",
        "loopback" => "loopback",
        "entrada" => "entrada",
        "ambas" => "mix+loopback",
        outro => outro,
    };
    format!("{a:04}-{m:02}-{d:02}_{h:02}-{mi:02}-{s:02}_{rotulo_fonte}.{formato}")
}

/// Escapa um campo para CSV (RFC 4180): envolve em aspas se contiver
/// vírgula, aspas ou quebra de linha, e duplica as aspas internas.
/// Escapa `\r` tal como `csv_escape` do radio-core (AU-M28): um `\r`
/// num título ou nome de ficheiro partia a linha do CSV.
fn csv_campo(valor: &str) -> String {
    if valor.contains(',')
        || valor.contains('"')
        || valor.contains('\n')
        || valor.contains('\r')
    {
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

/// Amostras descartadas pela captura em curso por o anel estar
/// cheio (AU-A15, AU-N5): sem gravação em curso, devolve 0. A UI
/// pode consultá-lo durante a gravação; o resumo de paragem
/// (`parar_gravacao_interno`) inclui sempre o total, para a prova
/// nunca ter buracos invisíveis ao operador.
#[tauri::command]
fn amostras_descartadas(estado: tauri::State<EstadoApp>) -> Result<u64, String> {
    amostras_descartadas_interno(&estado)
}

fn amostras_descartadas_interno(estado: &EstadoApp) -> Result<u64, String> {
    let captura = estado
        .captura
        .lock()
        .map_err(|_| "Captura bloqueada.".to_string())?;
    Ok(captura.amostras_descartadas())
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
/// WASAPI não é exposto pelo cpal: a fonte "loopback" é recusada com
/// o erro "Loopback indisponível no Windows — grave o mix no Play
/// It!" (DOC-C1) — nunca grava o microfone a fingir que é o mix.
/// Resultado de `iniciar_gravacao`: a mensagem para o operador E o
/// nome real do ficheiro que a gravação vai escrever. O backend já
/// calcula esse nome (`nome_ficheiro_gravacao` + `ficheiro_atual`
/// da sessão) — antes a UI previa-o com o relógio do browser, com
/// a corrida de 1 s do AU-N1 residual (a UI podia mostrar um
/// segundo diferente do ficheiro real). Agora a UI mostra o nome
/// que o backend devolve.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InicioGravacao {
    pub mensagem: String,
    pub ficheiro: String,
}

#[tauri::command]
fn iniciar_gravacao(
    config: ConfigGravacao,
    dispositivo: Option<String>,
    estado: tauri::State<EstadoApp>,
) -> Result<InicioGravacao, String> {
    iniciar_sessao(config, dispositivo, &estado)
}

/// Lógica de `iniciar_gravacao` sem o invólucro Tauri (para os testes).
fn iniciar_sessao(
    config: ConfigGravacao,
    dispositivo: Option<String>,
    estado: &EstadoApp,
) -> Result<InicioGravacao, String> {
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

    let mut sessao = estado
        .sessao
        .lock()
        .map_err(|_| "Estado da gravação bloqueado.".to_string())?;
    if sessao.is_some() {
        return Err("Já existe uma gravação em curso. Pare-a antes de iniciar outra.".to_string());
    }

    // Login (item 0.4, AU-C3): iniciar a gravação exige Operador ou
    // Admin. A verificação corre DEPOIS da validação da configuração
    // e do "já existe uma gravação em curso", para esses erros
    // continuarem a ser os primeiros — e ANTES de criar qualquer
    // pasta (AU-N4): sem permissão, não há efeitos no disco.
    exigir_permissao(estado, Permissao::ControlarGravacao, "iniciar a gravação")?;

    // A pasta base tem de existir ou poder ser criada (só depois da
    // permissão — AU-N4).
    let pasta_base = Path::new(&config.pasta);
    if let Err(e) = fs::create_dir_all(pasta_base) {
        return Err(format!(
            "Não foi possível criar a pasta de gravações {}: {e}",
            pasta_base.display()
        ));
    }

    // Limpeza automática ao iniciar: apaga as gravações mais
    // antigas que a retenção (nunca o segmento que vai começar).
    // Corre DEPOIS da verificação "já existe uma gravação em
    // curso" (AU-M29): tentar iniciar uma segunda gravação
    // (recusada) já não apaga ficheiros antigos. É "best-effort":
    // se falhar, a gravação arranca na mesma e o aviso vai na
    // mensagem de início.
    let limpeza = limpar_gravacoes_antigas(pasta_base, config.retencao_dias, None);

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

    Ok(InicioGravacao {
        mensagem: format!(
            "Gravação iniciada: {resumo}\n\
             Fonte: {fonte} | Formato de entrega: {formato} {bitrate} kbps | Corte: {corte} min | Retenção: {retencao} dias\n\
             Primeiro ficheiro: {pasta}/{ficheiro}\n\
             O ficheiro de prova é sempre WAV (com SHA-256 no fecho); o formato de entrega é uma conversão do WAV, via ffmpeg.{texto_limpeza}",
            fonte = config.fonte,
            formato = config.formato,
            bitrate = config.bitrate_kbps,
            corte = config.corte_minutos,
            retencao = config.retencao_dias,
            pasta = pasta_dia.to_string_lossy(),
            ficheiro = ficheiro,
        ),
        ficheiro,
    })
}

/// Para a gravação, fecha o segmento atual (com SHA-256) e devolve
/// o resumo da sessão: segmentos gravados e ficheiros convertidos.
fn parar_gravacao_interno(estado: &EstadoApp) -> Result<String, String> {
    // Login (item 0.4, AU-C3): parar a gravação exige Operador ou Admin.
    exigir_permissao(estado, Permissao::ControlarGravacao, "parar a gravação")?;
    let mut sessao = estado
        .sessao
        .lock()
        .map_err(|_| "Estado da gravação bloqueado.".to_string())?;
    let s = sessao
        .take()
        .ok_or_else(|| "Não há nenhuma gravação em curso.".to_string())?;
    let duracao_s = agora_epoch_s().saturating_sub(s.inicio_epoch_s);
    let (segmentos, convertidos, descartadas) = {
        let mut captura = estado
            .captura
            .lock()
            .map_err(|_| "Captura bloqueada.".to_string())?;
        let segmentos = captura.parar()?;
        let convertidos = captura.convertidos();
        // AU-N5: o total de amostras descartadas (anel cheio) lê-se
        // aqui, antes de a sessão se perder — vai para o resumo.
        let descartadas = captura.amostras_descartadas();
        (segmentos, convertidos, descartadas)
    };
    // Atualizar o índice das gravações com os segmentos fechados
    // (best-effort: um índice desatualizado não invalida a prova).
    let _ = indexar_gravacoes(Path::new(&s.config.pasta));
    let mut resumo = format!(
        "Gravação parada.\nFonte: {} | Formato de entrega: {}\nFicheiro: {}\nDuração registada: {} s\nSegmentos fechados (WAV, com SHA-256): {}",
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
    // AU-N5: a prova nunca tem buracos invisíveis — o total de
    // amostras descartadas (anel cheio, AU-A15) aparece sempre no
    // resumo de paragem; acima de zero, é um aviso explícito.
    if descartadas > 0 {
        resumo.push_str(&format!(
            "\nATENÇÃO: {descartadas} amostras descartadas durante a captura \
             (o anel de ~3 s encheu — há buracos na prova; ver o log)."
        ));
    } else {
        resumo.push_str("\nAmostras descartadas na captura: 0 (prova sem buracos).");
    }
    Ok(resumo)
}

#[tauri::command]
fn parar_gravacao(estado: tauri::State<EstadoApp>) -> Result<String, String> {
    parar_gravacao_interno(&estado)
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
fn limpar_gravacoes_antigas_cmd_interno(
    pasta: String,
    retencao_dias: u32,
    proteger: Option<String>,
    estado: &EstadoApp,
) -> Result<String, String> {
    // Login (item 0.4, AU-C3): a limpeza apaga ficheiros — exige
    // Operador ou Admin (ver `exigir_operador_ou_admin`).
    exigir_operador_ou_admin(estado, "limpar gravações antigas")?;
    let caminho = Path::new(&pasta);
    let proteger_caminho = proteger.as_deref().map(PathBuf::from);
    // Nunca apagar o ficheiro da sessão em curso, mesmo sem o
    // operador o indicar. A proteção é pelo CAMINHO REAL (AU-A16):
    // o segmento em gravação é o ficheiro de áudio mais recente
    // escrito desde o início da sessão — procurado no disco, não
    // pelo nome previsto (que podia divergir do real).
    let proteger_sessao = estado.sessao.lock().ok().and_then(|s| {
        s.as_ref().and_then(|sess| {
            listar_ficheiros_audio(caminho)
                .into_iter()
                .filter_map(|c| {
                    let modificado = fs::metadata(&c)
                        .ok()?
                        .modified()
                        .ok()?
                        .duration_since(UNIX_EPOCH)
                        .ok()?
                        .as_secs();
                    if modificado >= sess.inicio_epoch_s {
                        Some((modificado, c))
                    } else {
                        None
                    }
                })
                .max_by_key(|(modificado, _)| *modificado)
                .map(|(_, c)| c)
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

#[tauri::command]
fn limpar_gravacoes_antigas_cmd(
    pasta: String,
    retencao_dias: u32,
    proteger: Option<String>,
    estado: tauri::State<EstadoApp>,
) -> Result<String, String> {
    limpar_gravacoes_antigas_cmd_interno(pasta, retencao_dias, proteger, &estado)
}

/// Compacta a base de índice das gravações (`radio.db`): corre
/// `VACUUM` + `ANALYZE` e devolve o tamanho antes e depois.
fn compactar_base_dados_cmd_interno(pasta: String, estado: &EstadoApp) -> Result<String, String> {
    // Login (item 0.4, AU-C3): compactação exige Operador ou Admin
    // (ver `exigir_operador_ou_admin`).
    exigir_operador_ou_admin(estado, "compactar a base de dados")?;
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

#[tauri::command]
fn compactar_base_dados_cmd(pasta: String, estado: tauri::State<EstadoApp>) -> Result<String, String> {
    compactar_base_dados_cmd_interno(pasta, &estado)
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

/// Uma entrada do log de execução, tal como a Linha do Tempo a
/// mostra (AU-M25): o log real do Play It!, não dados de exemplo.
#[derive(Debug, Clone, Serialize)]
pub struct ItemLogTimeline {
    pub started_at: String,
    pub ended_at: Option<String>,
    pub codigo: Option<String>,
    pub titulo: String,
    pub artista: String,
    pub tipo: String,
    pub foi_ao_ar: bool,
}

/// Converte as entradas do log nas linhas que a Linha do Tempo
/// mostra (AU-M25).
fn itens_do_log(log: &PlayLog) -> Vec<ItemLogTimeline> {
    log.entries
        .iter()
        .map(|e| ItemLogTimeline {
            started_at: e.started_at.clone(),
            ended_at: e.ended_at.clone(),
            codigo: e.track_code.clone(),
            titulo: e.title_snapshot.clone(),
            artista: e.artist_snapshot.clone(),
            tipo: e.item_type.clone(),
            foi_ao_ar: e.aired,
        })
        .collect()
}

/// Lê o log de execução do Play It! a partir de um ficheiro CSV e
/// devolve as entradas (uma por item que foi ao ar ou tentou ir).
/// A Linha do Tempo usa estas entradas — com a hora real de cada
/// item — e o Arquivo para encontrar o ficheiro de gravação que
/// cobre esse instante e saltar para o segundo exato.
#[tauri::command]
fn ler_log_execucao(caminho: String) -> Result<Vec<ItemLogTimeline>, String> {
    let texto = fs::read_to_string(Path::new(&caminho))
        .map_err(|e| format!("Não foi possível ler o log {caminho}: {e}"))?;
    let log = log_do_csv(&texto)?;
    Ok(itens_do_log(&log))
}

/// Caminho do CSV diário do Play It! para hoje (hora da emissora):
/// `<pasta base>/Logs/log-AAAA-MM-DD.csv` (A3 — o Play It! grava-o
/// em append, com rotação por dia).
fn caminho_log_do_dia(pasta_base: &Path) -> PathBuf {
    let (a, m, d, _, _, _) = civil_de_epoch(agora_epoch_s());
    pasta_base
        .join("Logs")
        .join(format!("log-{a:04}-{m:02}-{d:02}.csv"))
}

/// Lê o log de execução do Play It! de HOJE a partir da pasta base
/// (A3): devolve o conteúdo do CSV diário, para a UI o pôr no estado
/// e gerar os relatórios sem colar manual. Erro quando o ficheiro
/// ainda não existe — o Play It! só o cria quando está a tocar com
/// a pasta base definida. A colagem manual continua disponível como
/// alternativa (log de outro dia, ou de outra máquina).
#[tauri::command]
fn ler_log_do_dia_csv(pasta_base: String) -> Result<String, String> {
    let caminho = caminho_log_do_dia(Path::new(&pasta_base));
    fs::read_to_string(&caminho).map_err(|_| {
        format!(
            "Não há log de hoje em {} — o Play It! ainda não gravou o log do dia \
             (só grava quando está a tocar com a pasta base definida). \
             Verifique a pasta base ou cole o CSV manualmente.",
            caminho.display()
        )
    })
}

/// Lê o log de execução do Play It! de HOJE a partir da pasta base
/// (A3), já convertido nas entradas da Linha do Tempo — o mesmo
/// ficheiro que [`ler_log_do_dia_csv`], sem o operador ter de
/// escolher o ficheiro à mão.
#[tauri::command]
fn ler_log_do_dia(pasta_base: String) -> Result<Vec<ItemLogTimeline>, String> {
    let texto = ler_log_do_dia_csv(pasta_base)?;
    let log = log_do_csv(&texto)?;
    Ok(itens_do_log(&log))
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
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            // Banco de operadores na pasta de configuração da app
            // (cria o Admin inicial `admin` / `admin123` quando vazio).
            let dir = app
                .path()
                .app_config_dir()
                .map_err(|e| format!("Sem pasta de configuração: {e}"))?;
            let banco = BancoOperadores::abrir(&dir.join(NOME_FICHEIRO_BANCO))
                .map_err(|e| format!("Não foi possível abrir o banco de operadores: {e}"))?;
            app.manage(EstadoApp {
                sessao: Mutex::new(None),
                captura: Mutex::new(Captura::novo()),
                banco: Mutex::new(banco),
                sessao_operador: Mutex::new(None),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            listar_operadores_login,
            iniciar_sessao_operador,
            sessao_operador_atual,
            terminar_sessao_operador,
            alterar_senha_operador,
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
            amostras_descartadas,
            iniciar_gravacao,
            parar_gravacao,
            ler_log_execucao,
            ler_log_do_dia_csv,
            ler_log_do_dia,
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
    use radio_core::operadores::{NOME_ADMIN_INICIAL, SENHA_TEMPORARIA_ADMIN_INICIAL};

    /// Abre sessão de Operador ("locutor"/"senha123") no estado de teste.
    fn logar_operador(estado: &EstadoApp) {
        let sessao = {
            let banco = estado.banco.lock().unwrap();
            banco
                .criar_operador("locutor", "senha123", NivelOperador::Operador)
                .unwrap();
            banco.autenticar("locutor", "senha123").unwrap()
        };
        *estado.sessao_operador.lock().unwrap() = Some(sessao);
    }

    #[test]
    fn civil_de_epoch_usa_a_hora_da_emissora() {
        // 2026-12-08T06:00:00Z = 03:00:00 na hora da emissora (-03:00).
        assert_eq!(civil_de_epoch(1_796_709_600), (2026, 12, 8, 3, 0, 0));
        // Meia-noite UTC cai no dia anterior na emissora.
        assert_eq!(civil_de_epoch(1_796_688_000), (2026, 12, 7, 21, 0, 0));
        // 06:00 na emissora = 09:00 UTC.
        assert_eq!(civil_de_epoch(1_796_720_400), (2026, 12, 8, 6, 0, 0));
    }

    #[test]
    fn nome_ficheiro_gravacao_formato_do_guia_na_hora_da_emissora() {
        // 1796709600 = 2026-12-08T06:00:00Z = 03:00:00-03:00.
        assert_eq!(
            nome_ficheiro_gravacao(1_796_709_600, "mix_interno", "mp3"),
            "2026-12-08_03-00-00_mix.mp3"
        );
        assert_eq!(
            nome_ficheiro_gravacao(1_796_709_600, "loopback", "aac"),
            "2026-12-08_03-00-00_loopback.aac"
        );
        assert_eq!(
            nome_ficheiro_gravacao(1_796_709_600, "entrada", "wav"),
            "2026-12-08_03-00-00_entrada.wav"
        );
    }

    #[test]
    fn csv_campo_escapa_virgulas_aspas_e_retorno_de_carro() {
        assert_eq!(csv_campo("simples"), "simples");
        assert_eq!(csv_campo("a,b"), "\"a,b\"");
        assert_eq!(csv_campo("diz \"olá\""), "\"diz \"\"olá\"\"\"");
        // AU-M28: o \r também obriga a aspas (como no radio-core).
        assert_eq!(csv_campo("linha\rpartida"), "\"linha\rpartida\"");
        assert_eq!(csv_campo("a\nb"), "\"a\nb\"");
    }

    #[test]
    fn gerar_relatorio_csv_vazio_so_tem_cabecalho() {
        let csv = gerar_relatorio_csv(Vec::new()).expect("CSV vazio");
        assert!(csv
            .starts_with("data_hora,codigo,titulo,artista,album,genero,duracao_segundos,sha256\n"));
        assert_eq!(csv.lines().count(), 1);
    }

    #[test]
    fn ler_log_execucao_le_o_log_real_do_play_it() {
        // AU-M25: a Linha do Tempo lê o log real (CSV do Play It!).
        let dir = std::env::temp_dir().join("record_it_teste_ler_log");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("criar pasta de teste");
        let caminho = dir.join("log.csv");
        fs::write(
            &caminho,
            "started_at,ended_at,track_code,title_snapshot,artist_snapshot,sha256_snapshot,item_type,origin,operator,aired,cut_reason\n\
             2026-12-08T06:05:00-03:00,2026-12-08T06:08:00-03:00,1234,Musica FM,Artista X,,musica,programado,operador,true,\n\
             2026-12-08T06:08:00-03:00,2026-12-08T06:08:30-03:00,55,Spot 0055,,,comercial,programado,operador,true,\n",
        )
        .unwrap();
        let itens = ler_log_execucao(caminho.to_string_lossy().into_owned())
            .expect("ler o log");
        assert_eq!(itens.len(), 2);
        assert_eq!(itens[0].titulo, "Musica FM");
        assert_eq!(itens[0].codigo.as_deref(), Some("1234"));
        assert_eq!(itens[0].tipo, "musica");
        assert!(itens[0].foi_ao_ar);
        assert_eq!(itens[1].tipo, "comercial");
        assert!(ler_log_execucao(dir.join("inexistente.csv").to_string_lossy().into_owned()).is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    /// A3: o log do dia lê-se a partir da pasta base, sem escolher o
    /// ficheiro — o ficheiro é `<base>/Logs/log-AAAA-MM-DD.csv` de
    /// hoje (hora da emissora); sem ele, erro claro.
    #[test]
    fn ler_log_do_dia_csv_le_o_log_de_hoje_a_partir_da_pasta_base() {
        let base = std::env::temp_dir().join("record_it_teste_log_do_dia");
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(base.join("Logs")).expect("criar Logs");
        let (a, m, d, _, _, _) = civil_de_epoch(agora_epoch_s());
        let caminho = base
            .join("Logs")
            .join(format!("log-{a:04}-{m:02}-{d:02}.csv"));
        fs::write(
            &caminho,
            "started_at,ended_at,track_code,title_snapshot,artist_snapshot,sha256_snapshot,item_type,origin,operator,aired,cut_reason\n\
             2026-12-08T06:05:00-03:00,2026-12-08T06:08:00-03:00,1234,Musica FM,Artista X,,musica,programado,operador,true,\n",
        )
        .unwrap();
        let texto =
            ler_log_do_dia_csv(base.to_string_lossy().into_owned()).expect("ler o log de hoje");
        assert!(texto.contains("Musica FM"));
        let itens = ler_log_do_dia(base.to_string_lossy().into_owned()).expect("ler os itens");
        assert_eq!(itens.len(), 1);
        assert_eq!(itens[0].titulo, "Musica FM");
        // Sem Logs/ (outra pasta base): erro, não pânico.
        let vazia = std::env::temp_dir().join("record_it_teste_log_do_dia_vazia");
        let _ = fs::remove_dir_all(&vazia);
        fs::create_dir_all(&vazia).unwrap();
        assert!(ler_log_do_dia_csv(vazia.to_string_lossy().into_owned()).is_err());
        let _ = fs::remove_dir_all(&base);
        let _ = fs::remove_dir_all(&vazia);
    }

    #[test]
    fn segunda_gravacao_recusada_nao_apaga_ficheiros_antigos() {
        // AU-M29: a limpeza corre DEPOIS da verificação "já existe
        // uma gravação em curso" — uma 2.ª tentativa recusada não
        // apaga nada.
        let estado = EstadoApp {
            sessao: Mutex::new(Some(SessaoGravacao {
                config: ConfigGravacao {
                    fonte: "loopback".to_string(),
                    formato: "mp3".to_string(),
                    bitrate_kbps: 128,
                    corte_minutos: 60,
                    pasta: String::new(),
                    retencao_dias: 90,
                },
                inicio_epoch_s: agora_epoch_s(),
                ficheiro_atual: String::new(),
            })),
            captura: Mutex::new(Captura::novo()),
            banco: Mutex::new(BancoOperadores::abrir_em_memoria().unwrap()),
            sessao_operador: Mutex::new(None),
        };
        let dir = std::env::temp_dir().join("record_it_teste_m29");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("2026-01-01")).unwrap();
        let velho = dir.join("2026-01-01").join("velho.mp3");
        fs::write(&velho, b"audio-falso").unwrap();
        // Recuar a mtime com std::fs::set_times (sem depender do `touch`).
        let tempos = std::fs::FileTimes::new().set_modified(
            UNIX_EPOCH + std::time::Duration::from_secs(agora_epoch_s() - 100 * 86_400),
        );
        std::fs::set_times(&velho, tempos).expect("recuar mtime");
        let config = ConfigGravacao {
            fonte: "loopback".to_string(),
            formato: "mp3".to_string(),
            bitrate_kbps: 128,
            corte_minutos: 60,
            pasta: dir.to_string_lossy().into_owned(),
            retencao_dias: 90,
        };
        let erro = iniciar_sessao(config, None, &estado)
            .expect_err("2.ª gravação com sessão ativa devia ser recusada");
        assert!(erro.contains("Já existe uma gravação em curso"), "erro: {erro}");
        assert!(
            velho.exists(),
            "o ficheiro antigo não pode ser apagado por uma tentativa recusada"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn listar_gravacoes_pasta_inexistente_devolve_vazio() {
        let lista =
            listar_gravacoes("pasta-que-nao-existe-12345".to_string()).expect("pasta inexistente");
        assert!(lista.is_empty());
    }

    #[test]
    fn amostras_descartadas_sem_gravacao_e_zero() {
        // AU-N5: sem gravação em curso, o contador exposto à UI é 0
        // (nunca erro) — a prova sem buracos lê-se como 0.
        let estado = EstadoApp::em_memoria();
        assert_eq!(
            amostras_descartadas_interno(&estado).expect("contador sem sessão"),
            0
        );
    }

    #[test]
    fn fixture_log_exemplo_usa_as_colunas_reais_do_playlog() {
        // DOC-M1: o fixture antigo tinha 13 colunas inventadas (e
        // comentários antes do cabeçalho) e era rejeitado pelo
        // próprio `PlayLog::from_csv`. O fixture atual é um CSV puro
        // (cabeçalho na 1.ª linha) e tem de ser lido de volta sem
        // erro, com os 5 itens de exemplo. Os SHA-256 são fictícios
        // (padrões a1…/b2…), só para demonstrar o formato.
        let texto = include_str!("../../fixtures/log-exemplo.csv");
        let log = PlayLog::from_csv(texto).expect("o fixture tem de ser um CSV de log válido");
        assert_eq!(log.len(), 5);
        assert_eq!(log.entries[0].title_snapshot, "Vinheta de hora");
        assert_eq!(log.entries[1].track_code.as_deref(), Some("0055"));
        assert_eq!(log.entries[3].item_type, "musica");
        assert!(log.entries.iter().all(|e| e.aired));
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
        let estado = EstadoApp::em_memoria();
        logar_operador(&estado);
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
        let estado = EstadoApp::em_memoria();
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
        let estado2 = EstadoApp::em_memoria();
        logar_operador(&estado2);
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

    // ─── Login de operadores (item 0.4, AU-C3/AU-A1) ───────────────

    /// Sem sessão, a app arranca como Visitante: a lista de login
    /// mostra o Admin inicial; relatórios e Arquivo continuam livres
    /// (não exigem sessão) — só a gravação e a gestão exigem login.
    #[test]
    fn sem_sessao_arranca_como_visitante_e_lista_o_admin() {
        let estado = EstadoApp::em_memoria();
        assert!(estado
            .sessao_operador
            .lock()
            .unwrap()
            .as_ref()
            .is_none());
        let lista = listar_operadores_login_interno(&estado).unwrap();
        assert_eq!(lista.len(), 1);
        assert_eq!(lista[0].nome, NOME_ADMIN_INICIAL);
        assert_eq!(lista[0].nivel, "admin");
        // Leitura (relatórios/Arquivo) não exige sessão.
        assert!(relatorio_musicas_do_log(
            "started_at,ended_at,track_code,title_snapshot,artist_snapshot,sha256_snapshot,item_type,origin,operator,aired,cut_reason\n\
             2026-12-08T06:05:00-03:00,2026-12-08T06:08:00-03:00,1234,Musica FM,Artista X,,musica,programado,operador,true,\n"
                .to_string()
        )
        .is_ok());
    }

    /// Login com a senha temporária abre a sessão com troca
    /// obrigatória; a troca forçada limpa o sinalizador; logout
    /// volta ao modo Visitante.
    #[test]
    fn login_admin_temporario_troca_forcada_e_logout() {
        let estado = EstadoApp::em_memoria();
        let info = iniciar_sessao_operador_interno(
            NOME_ADMIN_INICIAL.to_string(),
            SENHA_TEMPORARIA_ADMIN_INICIAL.to_string(),
            &estado,
        )
        .unwrap();
        assert_eq!(info.nome, NOME_ADMIN_INICIAL);
        assert!(info.trocar_senha);
        let info = alterar_senha_operador_interno(
            NOME_ADMIN_INICIAL.to_string(),
            SENHA_TEMPORARIA_ADMIN_INICIAL.to_string(),
            "senha-definitiva".to_string(),
            &estado,
        )
        .unwrap();
        assert!(!info.trocar_senha);
        if let Ok(mut s) = estado.sessao_operador.lock() {
            *s = None;
        }
        assert!(estado
            .sessao_operador
            .lock()
            .unwrap()
            .as_ref()
            .is_none());
        assert!(iniciar_sessao_operador_interno(
            NOME_ADMIN_INICIAL.to_string(),
            "senha-definitiva".to_string(),
            &estado,
        )
        .is_ok());
    }

    /// M1: com a senha temporária (`trocar_senha = true`), tudo é
    /// recusado no backend — só a troca da própria senha passa;
    /// depois da troca, a sessão já opera.
    #[test]
    fn trocar_senha_obrigatoria_bloqueia_tudo_menos_a_troca() {
        let estado = EstadoApp::em_memoria();
        iniciar_sessao_operador_interno(
            NOME_ADMIN_INICIAL.to_string(),
            SENHA_TEMPORARIA_ADMIN_INICIAL.to_string(),
            &estado,
        )
        .unwrap();
        let erro = exigir_permissao(&estado, Permissao::ControlarGravacao, "iniciar a gravação")
            .expect_err("senha temporária devia bloquear");
        assert!(erro.contains("trocar a senha temporária"), "erro: {erro}");
        let erro = exigir_operador_ou_admin(&estado, "gerir operadores")
            .expect_err("senha temporária devia bloquear");
        assert!(erro.contains("trocar a senha temporária"), "erro: {erro}");
        alterar_senha_operador_interno(
            NOME_ADMIN_INICIAL.to_string(),
            SENHA_TEMPORARIA_ADMIN_INICIAL.to_string(),
            "senha-definitiva".to_string(),
            &estado,
        )
        .unwrap();
        assert!(exigir_permissao(&estado, Permissao::ControlarGravacao, "iniciar a gravação").is_ok());
        assert!(exigir_operador_ou_admin(&estado, "gerir operadores").is_ok());
    }

    /// Sem sessão, iniciar/parar a gravação, limpar e compactar são
    /// recusados com a mensagem do modo Visitante; o Visitante
    /// também é recusado; o Operador passa na verificação de
    /// permissão (a gravação depois falha por falta de dispositivo
    /// neste VM — o erro já não é de permissão).
    #[test]
    fn sem_sessao_ou_visitante_nao_gravam_nem_limpam() {
        let estado = EstadoApp::em_memoria();
        let config = ConfigGravacao {
            fonte: "loopback".to_string(),
            formato: "mp3".to_string(),
            bitrate_kbps: 128,
            corte_minutos: 60,
            pasta: std::env::temp_dir()
                .join("record_it_teste_login_sem_sessao")
                .to_string_lossy()
                .into_owned(),
            retencao_dias: 90,
        };
        // AU-N4: garantir que a pasta não existe antes da tentativa
        // (uma corrida anterior, sem a correção, podia tê-la criado).
        let _ = fs::remove_dir_all(
            std::env::temp_dir().join("record_it_teste_login_sem_sessao"),
        );
        let erro = iniciar_sessao(config.clone(), None, &estado).unwrap_err();
        assert!(erro.contains("Sem sessão"), "erro: {erro}");
        assert!(erro.contains("Visitante"), "erro: {erro}");
        // AU-N4: a tentativa recusada não cria a pasta base — sem
        // permissão, não há efeitos no disco.
        assert!(
            !std::env::temp_dir()
                .join("record_it_teste_login_sem_sessao")
                .exists(),
            "a pasta base não pode ser criada por uma tentativa sem sessão"
        );
        let erro = parar_gravacao_interno(&estado).unwrap_err();
        assert!(erro.contains("Sem sessão"), "erro: {erro}");
        let dir = std::env::temp_dir().join("record_it_teste_login_limpar");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let erro =
            limpar_gravacoes_antigas_cmd_interno(dir.to_string_lossy().into_owned(), 90, None, &estado)
                .unwrap_err();
        assert!(erro.contains("Sem sessão"), "erro: {erro}");
        let erro =
            compactar_base_dados_cmd_interno(dir.to_string_lossy().into_owned(), &estado)
                .unwrap_err();
        assert!(erro.contains("Sem sessão"), "erro: {erro}");

        // Visitante: também recusado, com o nome na mensagem.
        let visitante = EstadoApp::em_memoria();
        {
            let banco = visitante.banco.lock().unwrap();
            banco
                .criar_operador("visita", "senha123", NivelOperador::Visitante)
                .unwrap();
            let sessao = banco.autenticar("visita", "senha123").unwrap();
            *visitante.sessao_operador.lock().unwrap() = Some(sessao);
        }
        let erro = iniciar_sessao(config.clone(), None, &visitante).unwrap_err();
        assert!(erro.contains("não tem permissão"), "erro: {erro}");
        assert!(erro.contains("visita"), "erro: {erro}");

        // Operador: passa na permissão (falha depois, sem dispositivo).
        let operador = EstadoApp::em_memoria();
        logar_operador(&operador);
        let config2 = ConfigGravacao {
            pasta: std::env::temp_dir()
                .join("record_it_teste_login_operador")
                .to_string_lossy()
                .into_owned(),
            ..config.clone()
        };
        // No Windows não arrancar a captura real (WASAPI sem placa
        // derruba o processo de testes — runs #5/#6 do CI).
        #[cfg(target_os = "windows")]
        {
            assert!(exigir_permissao(&operador, Permissao::ControlarGravacao, "iniciar a gravação").is_ok());
            return;
        }
        let erro = iniciar_sessao(config2, None, &operador).unwrap_err();
        assert!(!erro.contains("Sem sessão"), "erro: {erro}");
        assert!(!erro.contains("não tem permissão"), "erro: {erro}");
    }
}

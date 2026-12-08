//! Arquivo de gravações do Record It!: estimativas de tamanho,
//! limpeza automática de gravações antigas, índice SQLite dos
//! segmentos e compactação da base de dados.
//!
//! A gravação é prova: a limpeza APAGA ficheiros inteiros (nunca
//! edita uma gravação por dentro) e só corre com retenção definida
//! pelo operador, nunca sobre o segmento em gravação. A compactação
//! corre `VACUUM` + `ANALYZE` na base de índice (`radio.db`).
//!
//! O índice é uma base SQLite (`<pasta>/radio.db`, tabela
//! `segmentos`) criada e gerida através do executável `sqlite3` do
//! sistema — tal como a conversão de áudio usa o `ffmpeg` do sistema,
//! sem crate nova: o runtime continua offline e sem dependências de
//! rede. Se o `sqlite3` não existir, os comandos de índice e de
//! compactação devolvem um erro claro em vez de fingir que correu.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Cortes (splits) válidos, em minutos: 1, 5, 15, 30, 60 min e
/// 2, 4, 8, 12 e 24 horas.
pub const CORTES_VALIDOS_MINUTOS: [u32; 10] = [1, 5, 15, 30, 60, 120, 240, 480, 720, 1440];

/// Bitrates de entrega destacados na UI (os restantes valores
/// 32/96/192 kbps continuam válidos no backend).
pub const BITRATES_DESTACADOS_KBPS: [u32; 3] = [64, 128, 320];

/// Bitrate do WAV de prova (PCM 16-bit, estéreo, 44,1 kHz):
/// 44 100 × 16 × 2 / 1000 ≈ 1411 kbps. A taxa real depende do
/// dispositivo de entrada; este valor é a estimativa de referência
/// mostrada na UI.
pub const BITRATE_WAV_PROVA_KBPS: u32 = 1411;

/// Bytes gerados por uma hora de gravação a um dado bitrate
/// (bitrate em kbps = 1000 bits/s).
pub fn bytes_por_hora(bitrate_kbps: u32) -> u64 {
    (bitrate_kbps as u64)
        .saturating_mul(1000)
        .saturating_mul(3600)
        / 8
}

/// Bytes gerados por um dia (24 h) a um dado bitrate.
pub fn bytes_por_dia(bitrate_kbps: u32) -> u64 {
    bytes_por_hora(bitrate_kbps).saturating_mul(24)
}

/// Formata bytes em MB com uma casa decimal (MB decimal,
/// 1 MB = 1 000 000 bytes), ex.: 57,6 MB.
pub fn formatar_mb(bytes: u64) -> String {
    format!("{:.1} MB", bytes as f64 / 1_000_000.0).replace('.', ",")
}

/// Formata bytes em GB com duas casas decimais, ex.: 1,38 GB.
pub fn formatar_gb(bytes: u64) -> String {
    format!("{:.2} GB", bytes as f64 / 1_000_000_000.0).replace('.', ",")
}

/// Um corte é válido se estiver na lista de intervalos permitidos.
pub fn corte_valido_minutos(corte_minutos: u32) -> bool {
    CORTES_VALIDOS_MINUTOS.contains(&corte_minutos)
}

fn agora_epoch_s() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Extensões de ficheiros de gravação.
fn eh_audio(caminho: &Path) -> bool {
    caminho
        .extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| {
            matches!(
                ext.to_ascii_lowercase().as_str(),
                "mp3" | "aac" | "opus" | "m4a" | "wav"
            )
        })
        .unwrap_or(false)
}

/// Percorre a pasta de gravações (recursiva, incluindo as pastas
/// por dia `YYYY-MM-DD/`) e devolve os ficheiros de áudio.
pub fn listar_ficheiros_audio(pasta: &Path) -> Vec<PathBuf> {
    let mut lista = Vec::new();
    let mut pilha = vec![pasta.to_path_buf()];
    while let Some(dir) = pilha.pop() {
        let entradas = match fs::read_dir(&dir) {
            Ok(e) => e,
            Err(_) => continue,
        };
        for entrada in entradas.flatten() {
            let caminho = entrada.path();
            if caminho.is_dir() {
                pilha.push(caminho);
            } else if caminho.is_file() && eh_audio(&caminho) {
                lista.push(caminho);
            }
        }
    }
    lista.sort();
    lista
}

/// Resultado de uma limpeza automática.
#[derive(Debug, Clone)]
pub struct ResultadoLimpeza {
    pub apagados: usize,
    pub bytes_libertados: u64,
    pub mantidos: usize,
}

/// Apaga os ficheiros de gravação mais antigos que o período de
/// retenção (em dias), a partir da data de modificação de cada
/// ficheiro. NUNCA apaga o ficheiro `proteger` (o segmento em
/// gravação, quando indicado) nem ficheiros dentro do período.
/// Remove também as pastas de dia que ficam vazias. Devolve quantos
/// ficheiros foram apagados e quantos bytes foram libertados.
///
/// A retenção mínima é 1 dia. A limpeza apaga ficheiros inteiros —
/// nunca edita uma gravação.
pub fn limpar_gravacoes_antigas(
    pasta: &Path,
    retencao_dias: u32,
    proteger: Option<&Path>,
) -> Result<ResultadoLimpeza, String> {
    if retencao_dias == 0 {
        return Err("A retenção tem de ser de pelo menos 1 dia.".to_string());
    }
    let limite_s = agora_epoch_s().saturating_sub(retencao_dias as u64 * 86_400);
    let mut apagados = 0usize;
    let mut bytes_libertados = 0u64;
    let mut mantidos = 0usize;
    for caminho in listar_ficheiros_audio(pasta) {
        if let Some(p) = proteger {
            if caminho == p {
                mantidos += 1;
                continue;
            }
        }
        let meta = match fs::metadata(&caminho) {
            Ok(m) => m,
            Err(_) => {
                mantidos += 1;
                continue;
            }
        };
        let modificado_s = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(u64::MAX);
        if modificado_s < limite_s {
            let tamanho = meta.len();
            match fs::remove_file(&caminho) {
                Ok(()) => {
                    apagados += 1;
                    bytes_libertados += tamanho;
                }
                Err(_) => mantidos += 1,
            }
        } else {
            mantidos += 1;
        }
    }
    // Pastas de dia vazias: remover (só pastas vazias, sem tocar
    // em mais nada).
    if let Ok(entradas) = fs::read_dir(pasta) {
        for entrada in entradas.flatten() {
            let dir = entrada.path();
            if dir.is_dir() {
                let _ = fs::remove_dir(&dir);
            }
        }
    }
    Ok(ResultadoLimpeza {
        apagados,
        bytes_libertados,
        mantidos,
    })
}

// ---------------------------------------------------------------------------
// Índice SQLite (`radio.db`) — gerido pelo executável `sqlite3`
// ---------------------------------------------------------------------------

/// Caminho da base de índice das gravações.
pub fn caminho_base_dados(pasta: &Path) -> PathBuf {
    pasta.join("radio.db")
}

fn sqlite3_disponivel() -> bool {
    Command::new("sqlite3")
        .arg("--version")
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

fn correr_sqlite3(base_dados: &Path, sql: &str) -> Result<String, String> {
    if !sqlite3_disponivel() {
        return Err("O executável `sqlite3` não foi encontrado neste sistema. \
             Instale o pacote sqlite3 para usar o índice e a compactação \
             da base de dados."
            .to_string());
    }
    let saida = Command::new("sqlite3")
        .arg(base_dados)
        .arg(sql)
        .output()
        .map_err(|e| format!("Não foi possível correr o sqlite3: {e}"))?;
    if saida.status.success() {
        Ok(String::from_utf8_lossy(&saida.stdout).into_owned())
    } else {
        Err(format!(
            "O sqlite3 devolveu um erro: {}",
            String::from_utf8_lossy(&saida.stderr).trim()
        ))
    }
}

fn escapar_sql(valor: &str) -> String {
    valor.replace('\'', "''")
}

/// Cria a base de índice (`radio.db`) e a tabela `segmentos`, se
/// ainda não existirem. Tabela mínima: ficheiro, início, fim,
/// formato, bitrate e SHA-256 do segmento, e tamanho em bytes.
pub fn criar_indice(pasta: &Path) -> Result<PathBuf, String> {
    let base_dados = caminho_base_dados(pasta);
    if let Some(pai) = base_dados.parent() {
        fs::create_dir_all(pai)
            .map_err(|e| format!("Não foi possível criar a pasta {}: {e}", pai.display()))?;
    }
    correr_sqlite3(
        &base_dados,
        "CREATE TABLE IF NOT EXISTS segmentos (\
         caminho TEXT PRIMARY KEY, ficheiro TEXT NOT NULL, \
         inicio TEXT NOT NULL, fim TEXT, formato TEXT, \
         bitrate_kbps INTEGER, sha256 TEXT, tamanho_bytes INTEGER); \
         CREATE INDEX IF NOT EXISTS idx_segmentos_inicio \
         ON segmentos(inicio);",
    )?;
    Ok(base_dados)
}

/// (Re)indexa as gravações da pasta: cada ficheiro de áudio passa
/// a ter uma linha em `segmentos`. O início é lido do nome do
/// ficheiro (`YYYY-MM-DD_HH-MM-SS_...`) quando o nome segue o
/// padrão, senão usa-se a data de modificação. O SHA-256 fica vazio
/// (não se lê o ficheiro inteiro só para indexar); o hash de cada
/// segmento fechado é o que o gravador registou no fecho.
pub fn indexar_gravacoes(pasta: &Path) -> Result<usize, String> {
    let base_dados = criar_indice(pasta)?;
    let mut count = 0usize;
    for caminho in listar_ficheiros_audio(pasta) {
        let nome = caminho
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        // Sem padrão no nome, o início fica vazio (a data de
        // modificação continua disponível no sistema de ficheiros).
        let inicio = inicio_do_nome(&nome).unwrap_or_default();
        let formato = caminho
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let tamanho = fs::metadata(&caminho).map(|m| m.len()).unwrap_or(0);
        let sql = format!(
            "INSERT OR REPLACE INTO segmentos \
             (caminho, ficheiro, inicio, fim, formato, bitrate_kbps, sha256, tamanho_bytes) \
             VALUES ('{}', '{}', '{}', NULL, '{}', NULL, '', {});",
            escapar_sql(&caminho.to_string_lossy()),
            escapar_sql(&nome),
            escapar_sql(&inicio),
            escapar_sql(&formato),
            tamanho
        );
        correr_sqlite3(&base_dados, &sql)?;
        count += 1;
    }
    Ok(count)
}

/// Início (`YYYY-MM-DD HH:MM:SS`) lido do nome do ficheiro de
/// gravação (`YYYY-MM-DD_HH-MM-SS_...`), ou `None` se o nome não
/// seguir o padrão.
pub fn inicio_do_nome(nome: &str) -> Option<String> {
    if nome.len() < 19 {
        return None;
    }
    let bytes = nome.as_bytes();
    if bytes[4] != b'-'
        || bytes[7] != b'-'
        || bytes[10] != b'_'
        || bytes[13] != b'-'
        || bytes[16] != b'-'
    {
        return None;
    }
    let data = &nome[0..10];
    let hora = format!("{}:{}:{}", &nome[11..13], &nome[14..16], &nome[17..19]);
    if !data.chars().all(|c| c.is_ascii_digit() || c == '-')
        || !hora.chars().all(|c| c.is_ascii_digit() || c == ':')
    {
        return None;
    }
    Some(format!("{data} {hora}"))
}

/// Resultado de uma compactação da base de dados.
#[derive(Debug, Clone)]
pub struct ResultadoCompactacao {
    pub base_dados: String,
    pub antes_bytes: u64,
    pub depois_bytes: u64,
}

/// Compacta a base de índice (`VACUUM` + `ANALYZE`) e devolve o
/// tamanho antes e depois. A base é (re)indexada primeiro, para a
/// compactação trabalhar sobre o índice atual.
pub fn compactar_base_dados(pasta: &Path) -> Result<ResultadoCompactacao, String> {
    let _ = indexar_gravacoes(pasta)?;
    let base_dados = caminho_base_dados(pasta);
    let antes = fs::metadata(&base_dados).map(|m| m.len()).unwrap_or(0);
    correr_sqlite3(&base_dados, "VACUUM; ANALYZE;")?;
    let depois = fs::metadata(&base_dados).map(|m| m.len()).unwrap_or(0);
    Ok(ResultadoCompactacao {
        base_dados: base_dados.to_string_lossy().into_owned(),
        antes_bytes: antes,
        depois_bytes: depois,
    })
}

/// Espaço livre em bytes no sistema de ficheiros da pasta (Linux,
/// via `df`), ou `None` se não for possível determinar.
pub fn espaco_livre_bytes(pasta: &Path) -> Option<u64> {
    let alvo = if pasta.exists() {
        pasta.to_path_buf()
    } else {
        pasta
            .parent()
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| PathBuf::from("."))
    };
    let saida = Command::new("df")
        .arg("-k")
        .arg("--output=avail")
        .arg(&alvo)
        .output()
        .ok()?;
    if !saida.status.success() {
        return None;
    }
    let texto = String::from_utf8_lossy(&saida.stdout);
    texto
        .lines()
        .nth(1)
        .and_then(|l| l.trim().parse::<u64>().ok())
        .map(|kb| kb.saturating_mul(1024))
}

/// Idade máxima de um ficheiro em segundos, dado um período de
/// retenção em dias (para testes e para a UI).
pub fn segundos_retencao(retencao_dias: u32) -> u64 {
    retencao_dias as u64 * 86_400
}

#[allow(dead_code)]
fn _duracao_para_teste(_d: Duration) {}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration as StdDuration;

    #[test]
    fn bytes_por_hora_128_kbps_sao_57_6_mb() {
        // 128 000 bits/s × 3600 s / 8 = 57 600 000 bytes = 57,6 MB.
        assert_eq!(bytes_por_hora(128), 57_600_000);
        assert_eq!(formatar_mb(57_600_000), "57,6 MB");
        assert_eq!(bytes_por_hora(64), 28_800_000);
        assert_eq!(bytes_por_hora(320), 144_000_000);
        assert_eq!(bytes_por_dia(128), 1_382_400_000);
        assert_eq!(formatar_gb(1_382_400_000), "1,38 GB");
        // A prova WAV (1411 kbps) é muito maior que a entrega.
        assert!(bytes_por_hora(BITRATE_WAV_PROVA_KBPS) > bytes_por_hora(320));
    }

    #[test]
    fn cortes_validos_incluem_1_min_e_24_h_e_recusam_outros() {
        for c in [1, 5, 15, 30, 60, 120, 240, 480, 720, 1440] {
            assert!(corte_valido_minutos(c), "{c} devia ser válido");
        }
        for c in [0, 2, 10, 45, 90, 300, 1441] {
            assert!(!corte_valido_minutos(c), "{c} devia ser inválido");
        }
        let _ = StdDuration::from_secs(1);
    }

    #[test]
    fn inicio_do_nome_le_o_padrao_de_ficheiro() {
        assert_eq!(
            inicio_do_nome("2026-12-08_06-00-00_loopback.mp3"),
            Some("2026-12-08 06:00:00".to_string())
        );
        assert_eq!(inicio_do_nome("notas.txt"), None);
        assert_eq!(inicio_do_nome("2026-12-08.mp3"), None);
    }

    fn ficheiro_antigo(dir: &Path, nome: &str, dias_atras: u64) {
        let caminho = dir.join(nome);
        fs::write(&caminho, b"audio-falso").unwrap();
        // Recuar a data de modificação com `touch -d`.
        let _ = Command::new("touch")
            .arg("-d")
            .arg(format!("@{}", agora_epoch_s() - dias_atras * 86_400))
            .arg(&caminho)
            .output();
    }

    #[test]
    fn limpeza_apaga_so_os_antigos_e_nunca_o_protegido() {
        let dir = std::env::temp_dir().join("record_it_teste_limpeza");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("2026-12-01")).unwrap();
        ficheiro_antigo(&dir.join("2026-12-01"), "velho.mp3", 100);
        ficheiro_antigo(&dir.join("2026-12-01"), "protegido.mp3", 100);
        ficheiro_antigo(&dir.join("2026-12-01"), "recente.mp3", 1);
        let protegido = dir.join("2026-12-01").join("protegido.mp3");
        let r =
            limpar_gravacoes_antigas(&dir, 90, Some(&protegido)).expect("a limpeza devia correr");
        assert_eq!(r.apagados, 1, "só o velho devia ser apagado");
        assert_eq!(r.mantidos, 2, "protegido + recente mantidos");
        assert!(r.bytes_libertados > 0);
        assert!(!dir.join("2026-12-01").join("velho.mp3").exists());
        assert!(protegido.exists(), "o segmento protegido nunca é apagado");
        assert!(dir.join("2026-12-01").join("recente.mp3").exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn limpeza_com_retencao_zero_da_erro() {
        let dir = std::env::temp_dir().join("record_it_teste_limpeza_zero");
        let _ = fs::create_dir_all(&dir);
        assert!(limpar_gravacoes_antigas(&dir, 0, None).is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn compactacao_cria_indice_e_reduz_a_base_depois_de_apagar() {
        let dir = std::env::temp_dir().join("record_it_teste_compactacao");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("2026-12-08")).unwrap();
        fs::write(
            dir.join("2026-12-08")
                .join("2026-12-08_06-00-00_loopback.mp3"),
            b"x",
        )
        .unwrap();
        fs::write(
            dir.join("2026-12-08")
                .join("2026-12-08_07-00-00_loopback.mp3"),
            b"y",
        )
        .unwrap();
        let n = indexar_gravacoes(&dir).expect("indexar devia correr");
        assert_eq!(n, 2);
        // Encher a base com linhas temporárias e apagá-las: fica
        // espaço livre dentro do ficheiro, que o VACUUM devolve.
        let base = caminho_base_dados(&dir);
        let mut sql = String::from("BEGIN;");
        for i in 0..200 {
            sql.push_str(&format!(
                "INSERT INTO segmentos (caminho, ficheiro, inicio, formato, tamanho_bytes) \
                 VALUES ('/tmp/lixo-{i}.mp3', 'lixo-{i}.mp3', '2026-01-01 00:00:00', 'mp3', 12345);"
            ));
        }
        sql.push_str("COMMIT;");
        correr_sqlite3(&base, &sql).expect("encher a base");
        correr_sqlite3(&base, "DELETE FROM segmentos WHERE ficheiro LIKE 'lixo-%';")
            .expect("apagar as linhas temporárias");
        let antes = fs::metadata(&base).map(|m| m.len()).unwrap_or(0);
        let r = compactar_base_dados(&dir).expect("compactar devia correr");
        assert_eq!(r.antes_bytes, antes);
        assert!(
            r.depois_bytes < r.antes_bytes,
            "depois do VACUUM a base devia encolher (antes {}, depois {})",
            r.antes_bytes,
            r.depois_bytes
        );
        assert!(caminho_base_dados(&dir).exists());
        // O índice tem as duas linhas reais.
        let saida = correr_sqlite3(&caminho_base_dados(&dir), "SELECT COUNT(*) FROM segmentos;")
            .expect("contar linhas");
        assert!(
            saida.trim() == "2",
            "o índice devia ter 2 linhas, veio: {saida}"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn segundos_retencao_90_dias() {
        assert_eq!(segundos_retencao(90), 90 * 86_400);
    }
}

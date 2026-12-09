// record-it/src-tauri/src/captura.rs — Captura de áudio do Record It!.
//
// O Record It! grava a PROVA do que foi ao ar: a captura é feita a
// partir de um dispositivo de entrada do SO — no Linux, o dispositivo
// "Monitor" do PipeWire/PulseAudio (o loopback do mix da placa); no
// Windows, o cpal NÃO expõe o loopback WASAPI, por isso a fonte
// "loopback" no Windows é uma pendência (ver `iniciar`, abaixo).
//
// A gravação do MIX BUS interno (o PCM que sai do motor do Play It!)
// faz-se no Play It! (`motor_gravar_mix`, em play-it/src-tauri) —
// o Record It! lista esses ficheiros com `listar_gravacoes` e usa-os
// nos relatórios. A fonte "mix_interno" aqui é, por isso, recusada
// com uma mensagem que aponta para o Play It!.
//
// Arquitetura (igual à do Play It!):
//   * a thread de captura é dona do `cpal::Stream` de entrada (o
//     `Stream` não é `Send` — nunca atravessa threads);
//   * o callback de entrada SÓ empurra amostras para um `RingBuffer`
//     (nunca aloca, nunca faz lock, nunca lê ficheiro);
//   * a thread de captura drena o anel e escreve no `Gravador` do
//     radio-core (WAV PCM 16-bit, com SHA-256 no fecho);
//   * ao fechar um segmento, se o formato configurado não for `wav`
//     e o `ffmpeg` existir, converte-se o segmento (mp3/aac/opus) —
//     o WAV original fica sempre guardado, como prova.
//
// Formato: WAV em v1 (o guia §6.2 propõe mp3 como omissão, mas o mp3
// precisa de um codificador; a conversão via ffmpeg depois do fecho
// é o caminho documentado, não um atalho escondido).

use radio_core::{Gravador, RelogioSistema, RingBuffer, SegmentoGravacao};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

/// Configuração de captura (espelha `ConfigGravacao` em `lib.rs`).
#[derive(Debug, Clone)]
pub struct ConfigCaptura {
    /// "loopback" (monitor) ou "entrada" (dispositivo de entrada).
    pub fonte: String,
    /// Nome do dispositivo de entrada (None = dispositivo por omissão).
    pub dispositivo: Option<String>,
    /// "wav" | "mp3" | "aac" | "opus" — formato de entrega; o ficheiro
    /// de prova é sempre WAV.
    pub formato: String,
    pub bitrate_kbps: u32,
    pub corte_ms: u64,
    pub pasta: PathBuf,
}

/// Lista os dispositivos de entrada disponíveis (nomes do cpal).
/// No Linux, os monitores do PipeWire/PulseAudio aparecem aqui como
/// "Monitor of …" — é o dispositivo a escolher para o loopback.
pub fn dispositivos_entrada() -> Vec<String> {
    use cpal::traits::HostTrait;
    let host = cpal::default_host();
    match host.input_devices() {
        Ok(dispositivos) => dispositivos
            .filter_map(|d| {
                use cpal::traits::DeviceTrait;
                d.name().ok()
            })
            .collect(),
        Err(_) => Vec::new(),
    }
}

/// Converte um segmento WAV fechado para o formato de entrega
/// (mp3/aac/opus) com o `ffmpeg`. O WAV original fica guardado
/// (é a prova). Devolve o caminho do ficheiro convertido, ou `None`
/// quando o `ffmpeg` não existe ou a conversão falha.
pub fn converter_segmento(wav: &Path, formato: &str, bitrate_kbps: u32) -> Option<PathBuf> {
    let (codec, extensao) = match formato {
        "mp3" => ("libmp3lame", "mp3"),
        "aac" => ("aac", "aac"),
        "opus" => ("libopus", "opus"),
        _ => return None,
    };
    let saida = wav.with_extension(extensao);
    let estado = std::process::Command::new("ffmpeg")
        .arg("-y")
        .arg("-v")
        .arg("error")
        .arg("-i")
        .arg(wav)
        .arg("-c:a")
        .arg(codec)
        .arg("-b:a")
        .arg(format!("{bitrate_kbps}k"))
        .arg(&saida)
        .status()
        .ok()?;
    if estado.success() {
        Some(saida)
    } else {
        None
    }
}

fn agora_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// Estado de uma captura em curso, guardado em `EstadoApp`.
pub struct Captura {
    thread: Option<JoinHandle<()>>,
    parar: Arc<AtomicBool>,
    segmentos: Arc<Mutex<Vec<SegmentoGravacao>>>,
    convertidos: Arc<Mutex<Vec<PathBuf>>>,
    gravador: Arc<Mutex<Option<Gravador>>>,
    pub dispositivo: Option<String>,
}

impl Captura {
    pub fn novo() -> Self {
        Self {
            thread: None,
            parar: Arc::new(AtomicBool::new(false)),
            segmentos: Arc::new(Mutex::new(Vec::new())),
            convertidos: Arc::new(Mutex::new(Vec::new())),
            gravador: Arc::new(Mutex::new(None)),
            dispositivo: None,
        }
    }

    pub fn a_gravar(&self) -> bool {
        self.thread.is_some()
    }

    /// Arranca a captura. `fonte` é "loopback" ou "entrada".
    /// "mix_interno"/"ambas" são recusadas: o mix bus grava-se no
    /// Play It! (`motor_gravar_mix`).
    pub fn iniciar(&mut self, config: ConfigCaptura) -> Result<String, String> {
        if self.thread.is_some() {
            return Err("Já existe uma gravação em curso.".to_string());
        }
        match config.fonte.as_str() {
            "loopback" | "entrada" => {}
            "mix_interno" | "ambas" => {
                return Err("A gravação do mix bus interno faz-se no Play It! \
                     (comando motor_gravar_mix) — o Record It! grava a \
                     prova a partir do loopback/monitor do SO. Escolha a \
                     fonte \"loopback\" (monitor) ou \"entrada\"."
                    .to_string());
            }
            outro => return Err(format!("Fonte desconhecida: \"{outro}\"")),
        }
        let (tx, rx) = std::sync::mpsc::channel::<Result<(String, u32, u16), String>>();
        let parar = Arc::clone(&self.parar);
        let segmentos = Arc::clone(&self.segmentos);
        let convertidos = Arc::clone(&self.convertidos);
        let gravador_arc = Arc::clone(&self.gravador);
        let handle = std::thread::Builder::new()
            .name("record-it-captura".to_string())
            .spawn(move || {
                // Se a captura falhar ANTES de informar o dispositivo,
                // o erro tem de chegar a `iniciar` pelo canal — senão
                // ele esperaria 10 s e devolveria "tempo esgotado".
                if let Err(e) = capturar(config, parar, segmentos, convertidos, gravador_arc, &tx) {
                    let _ = tx.send(Err(e.clone()));
                    eprintln!("[record-it] thread de captura terminou com erro: {e}");
                }
            })
            .map_err(|e| format!("não foi possível arrancar a thread de captura: {e}"))?;

        match rx.recv_timeout(Duration::from_secs(10)) {
            Ok(Ok((nome, taxa, canais))) => {
                self.thread = Some(handle);
                self.dispositivo = Some(nome.clone());
                Ok(format!(
                    "gravação a correr a partir de {nome} ({taxa} Hz, {canais} canais)"
                ))
            }
            Ok(Err(e)) => {
                let _ = handle.join();
                Err(e)
            }
            Err(_) => {
                self.parar.store(true, Ordering::Relaxed);
                let _ = handle.join();
                self.parar.store(false, Ordering::Relaxed);
                Err("tempo esgotado a abrir o dispositivo de entrada".to_string())
            }
        }
    }

    /// Para a captura, fecha o segmento atual (com SHA-256) e
    /// devolve os segmentos gravados nesta sessão.
    pub fn parar(&mut self) -> Result<Vec<SegmentoGravacao>, String> {
        self.parar.store(true, Ordering::Relaxed);
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
        self.parar.store(false, Ordering::Relaxed);
        // Fechar o segmento que ficou aberto (se a thread já não o
        // fechou ao sair).
        if let Ok(mut g) = self.gravador.lock() {
            if let Some(mut grav) = g.take() {
                if let Ok(Some(seg)) = grav.fechar(agora_ms()) {
                    if let Ok(mut lista) = self.segmentos.lock() {
                        lista.push(seg);
                    }
                }
            }
        }
        self.dispositivo = None;
        self.segmentos
            .lock()
            .map(|lista| lista.clone())
            .map_err(|_| "Segmentos bloqueados.".to_string())
    }

    /// Ficheiros convertidos (mp3/aac/opus) nesta sessão.
    pub fn convertidos(&self) -> Vec<PathBuf> {
        self.convertidos
            .lock()
            .map(|lista| lista.clone())
            .unwrap_or_default()
    }
}

/// Corpo da thread de captura: cria o stream de entrada (e é dona
/// dele), informa o dispositivo/taxa/canais e grava até parar.
fn capturar(
    config: ConfigCaptura,
    parar: Arc<AtomicBool>,
    segmentos: Arc<Mutex<Vec<SegmentoGravacao>>>,
    convertidos: Arc<Mutex<Vec<PathBuf>>>,
    gravador_arc: Arc<Mutex<Option<Gravador>>>,
    tx: &std::sync::mpsc::Sender<Result<(String, u32, u16), String>>,
) -> Result<(), String> {
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    let host = cpal::default_host();
    let dispositivo = match &config.dispositivo {
        Some(nome) => {
            let mut encontrado = None;
            if let Ok(lista) = host.input_devices() {
                for d in lista {
                    if d.name().map(|n| n == *nome).unwrap_or(false) {
                        encontrado = Some(d);
                        break;
                    }
                }
            }
            encontrado
                .ok_or_else(|| format!("Dispositivo de entrada não encontrado: \"{nome}\""))?
        }
        None => host.default_input_device().ok_or_else(|| {
            "nenhum dispositivo de entrada de áudio encontrado. \
                 No Linux, escolha o dispositivo \"Monitor\" do PipeWire/PulseAudio; \
                 no Windows, o loopback WASAPI não é exposto pelo cpal (pendência)."
                .to_string()
        })?,
    };
    let nome_dispositivo = dispositivo
        .name()
        .unwrap_or_else(|_| "dispositivo de entrada".to_string());
    let config_suportada = dispositivo
        .default_input_config()
        .map_err(|e| format!("não foi possível obter a configuração de entrada: {e}"))?;
    let taxa = config_suportada.sample_rate().0;
    let canais = config_suportada.channels();
    let formato = config_suportada.sample_format();
    let stream_config = config_suportada.config();

    // O Gravador do radio-core (WAV, com SHA-256 no fecho).
    let gravador = Gravador::novo(
        radio_core::ConfigGravacao {
            sample_rate: taxa,
            channels: canais,
            corte_ms: config.corte_ms,
            pasta: config.pasta.clone(),
            fonte: "loopback".to_string(),
        },
        Box::new(RelogioSistema::default()),
    );
    if let Ok(mut g) = gravador_arc.lock() {
        *g = Some(gravador);
    }

    // Anel entre o callback de entrada e esta thread.
    let anel = Arc::new(RingBuffer::novo(1 << 18));
    let erro_cb = |err| eprintln!("[record-it] erro no stream de entrada: {err}");
    let stream = match formato {
        cpal::SampleFormat::F32 => {
            let anel_cb = Arc::clone(&anel);
            dispositivo
                .build_input_stream(
                    &stream_config,
                    move |dados: &[f32], _: &cpal::InputCallbackInfo| {
                        anel_cb.empurrar(dados);
                    },
                    erro_cb,
                    None,
                )
                .map_err(|e| format!("não foi possível abrir o stream de entrada: {e}"))?
        }
        cpal::SampleFormat::I16 => {
            let anel_cb = Arc::clone(&anel);
            let mut temp: Vec<f32> = Vec::new();
            dispositivo
                .build_input_stream(
                    &stream_config,
                    move |dados: &[i16], _: &cpal::InputCallbackInfo| {
                        // Buffer reutilizado: o callback nunca aloca.
                        if temp.len() != dados.len() {
                            temp.resize(dados.len(), 0.0);
                        }
                        for (saida, entrada) in temp.iter_mut().zip(dados.iter()) {
                            *saida = *entrada as f32 / i16::MAX as f32;
                        }
                        anel_cb.empurrar(&temp);
                    },
                    erro_cb,
                    None,
                )
                .map_err(|e| format!("não foi possível abrir o stream de entrada: {e}"))?
        }
        cpal::SampleFormat::U16 => {
            let anel_cb = Arc::clone(&anel);
            let mut temp: Vec<f32> = Vec::new();
            dispositivo
                .build_input_stream(
                    &stream_config,
                    move |dados: &[u16], _: &cpal::InputCallbackInfo| {
                        // Buffer reutilizado: o callback nunca aloca.
                        if temp.len() != dados.len() {
                            temp.resize(dados.len(), 0.0);
                        }
                        for (saida, entrada) in temp.iter_mut().zip(dados.iter()) {
                            *saida = (*entrada as f32 / u16::MAX as f32) * 2.0 - 1.0;
                        }
                        anel_cb.empurrar(&temp);
                    },
                    erro_cb,
                    None,
                )
                .map_err(|e| format!("não foi possível abrir o stream de entrada: {e}"))?
        }
        outro => {
            // O erro é enviado pelo chamador (ver `iniciar`).
            return Err(format!(
                "formato de amostra de entrada não suportado pelo Record It!: {outro:?}"
            ));
        }
    };
    stream
        .play()
        .map_err(|e| format!("não foi possível iniciar o stream de entrada: {e}"))?;
    let _ = tx.send(Ok((nome_dispositivo, taxa, canais)));

    // Drenar o anel para o Gravador até parar.
    let mut temp: Vec<f32> = vec![0.0; 4096 * canais as usize];
    loop {
        if parar.load(Ordering::Relaxed) {
            break;
        }
        let lidas = anel.drenar(&mut temp);
        if lidas == 0 {
            std::thread::sleep(Duration::from_millis(5));
            continue;
        }
        if let Ok(mut g) = gravador_arc.lock() {
            if let Some(grav) = g.as_mut() {
                match grav.escrever(&temp[..lidas], agora_ms()) {
                    Ok(Some(segmento)) => {
                        // Corte: converter o segmento fechado, se o
                        // formato de entrega não for WAV.
                        if config.formato != "wav" {
                            if let Some(convertido) = converter_segmento(
                                &segmento.caminho,
                                &config.formato,
                                config.bitrate_kbps,
                            ) {
                                if let Ok(mut lista) = convertidos.lock() {
                                    lista.push(convertido);
                                }
                            }
                        }
                        if let Ok(mut lista) = segmentos.lock() {
                            lista.push(segmento);
                        }
                    }
                    Ok(None) => {}
                    Err(e) => eprintln!("[record-it] erro a escrever a gravação: {e}"),
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn iniciar_sem_dispositivo_de_entrada_da_erro_honesto() {
        // Este VM não tem dispositivos de entrada: a captura tem de
        // falhar com uma mensagem clara (e não fingir que gravou).
        let dispositivos = dispositivos_entrada();
        // No Windows, o loopback WASAPI não é exposto pelo cpal
        // (pendência documentada): abrir um stream de entrada num
        // runner sem placa de som já derrubou o processo de testes
        // com STATUS_ACCESS_VIOLATION dentro do WASAPI. Por isso,
        // no Windows este teste só verifica a enumeração; o caminho
        // de erro honesto do `iniciar` é coberto no Linux.
        #[cfg(target_os = "windows")]
        {
            let _ = dispositivos;
            return;
        }
        #[cfg(not(target_os = "windows"))]
        if dispositivos.is_empty() {
            let mut captura = Captura::novo();
            let config = ConfigCaptura {
                fonte: "loopback".to_string(),
                dispositivo: None,
                formato: "wav".to_string(),
                bitrate_kbps: 128,
                corte_ms: 900_000,
                pasta: std::env::temp_dir().join("record_it_teste_sem_dispositivo"),
            };
            let erro = captura
                .iniciar(config)
                .expect_err("sem dispositivo de entrada, a captura devia falhar");
            assert!(
                erro.contains("nenhum dispositivo de entrada")
                    || erro.contains("não foi possível obter a configuração de entrada"),
                "erro honesto esperado, veio: {erro}"
            );
            assert!(!captura.a_gravar());
        }
    }

    #[test]
    fn mix_interno_e_recusado_e_aponta_para_o_play_it() {
        let mut captura = Captura::novo();
        let config = ConfigCaptura {
            fonte: "mix_interno".to_string(),
            dispositivo: None,
            formato: "wav".to_string(),
            bitrate_kbps: 128,
            corte_ms: 900_000,
            pasta: std::env::temp_dir().join("record_it_teste_mix"),
        };
        let erro = captura
            .iniciar(config)
            .expect_err("mix_interno devia ser recusado");
        assert!(erro.contains("Play It!"), "erro: {erro}");
    }

    #[test]
    fn converter_segmento_wav_para_mp3_com_ffmpeg() {
        // Um WAV real de 2 s (o fixture deste repositório, em
        // `fixtures/audio/`) convertido para MP3.
        let wav = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../fixtures/audio/musica-teste.wav");
        let dir = std::env::temp_dir().join("record_it_teste_converter");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("criar pasta de teste");
        let copia = dir.join("musica-teste.wav");
        std::fs::copy(&wav, &copia).expect("copiar o WAV de teste");
        let convertido = converter_segmento(&copia, "mp3", 128)
            .expect("a conversão WAV→MP3 com ffmpeg devia funcionar");
        assert!(convertido.exists());
        assert_eq!(convertido.extension().and_then(|e| e.to_str()), Some("mp3"));
        // A prova (WAV) fica guardada.
        assert!(copia.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}

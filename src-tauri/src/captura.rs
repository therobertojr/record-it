// record-it/src-tauri/src/captura.rs — Captura de áudio do Record It!.
//
// O Record It! grava a PROVA do que foi ao ar: a captura é feita a
// partir de um dispositivo de entrada do SO — no Linux, o dispositivo
// "Monitor" do PipeWire/PulseAudio (o loopback do mix da placa); no
// Windows, o cpal NÃO expõe o loopback WASAPI, por isso a fonte
// "loopback" é RECUSADA no Windows com erro explícito (DOC-C1, ver
// `iniciar`): sem a recusa, `capturar()` cairia em
// `default_input_device()` e, com microfone presente, gravaria o
// MICROFONE a fingir que era o mix. No Windows, grave o mix no
// Play It! (botão "Gravar mix", `motor_gravar_mix`).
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
//     (nunca aloca, nunca faz lock, nunca lê ficheiro); se o anel
//     estiver cheio, as amostras descartadas são contadas num
//     contador atómico e registadas em log pela thread de captura
//     (AU-A15) — nunca em silêncio;
//   * a thread de captura drena o anel e escreve no `Gravador` do
//     radio-core (WAV PCM 16-bit, com SHA-256 no fecho);
//   * ao fechar um segmento, se o formato configurado não for `wav`
//     e o `ffmpeg` existir, o segmento vai para uma FILA de conversão
//     (thread separada) — a conversão NUNCA corre dentro do laço de
//     drenagem, para não perder áudio no corte (AU-A15). O WAV
//     original fica sempre guardado, como prova.
//
// Formato: WAV em v1 (o guia §6.2 propõe mp3 como omissão, mas o mp3
// precisa de um codificador; a conversão via ffmpeg depois do fecho
// é o caminho documentado, não um atalho escondido).

use radio_core::{Gravador, RelogioSistema, RingBuffer, SegmentoGravacao};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

/// No Windows, os processos filhos não abrem janela de consola
/// (`CREATE_NO_WINDOW`, 0x08000000): sem isto, cada conversão de
/// segmento com `ffmpeg` mostrava uma janela de CMD (itens 5 e 8 do
/// feedback v0.1.0). Noutros sistemas operativos não faz nada, para
/// o mesmo código compilar no Linux (o CI corre nos dois).
#[cfg(target_os = "windows")]
fn sem_janela(comando: &mut std::process::Command) -> &mut std::process::Command {
    use std::os::windows::process::CommandExt;
    comando.creation_flags(0x08000000)
}

#[cfg(not(target_os = "windows"))]
fn sem_janela(comando: &mut std::process::Command) -> &mut std::process::Command {
    comando
}

/// Um segmento fechado à espera de conversão (fila da thread de
/// conversão — ver `Captura::iniciar`).
struct PedidoConversao {
    caminho: PathBuf,
    formato: String,
    bitrate_kbps: u32,
}

/// Corpo da thread de conversão: tira segmentos fechados da fila e
/// converte-os (mp3/aac/opus) com o `ffmpeg`. Corre fora do laço de
/// drenagem da captura (AU-A15): uma conversão longa nunca atrasa a
/// escrita do segmento seguinte nem faz o anel descartar amostras.
fn thread_conversao(
    rx: std::sync::mpsc::Receiver<PedidoConversao>,
    convertidos: Arc<Mutex<Vec<PathBuf>>>,
) {
    while let Ok(pedido) = rx.recv() {
        match converter_segmento(&pedido.caminho, &pedido.formato, pedido.bitrate_kbps) {
            Some(convertido) => {
                if let Ok(mut lista) = convertidos.lock() {
                    lista.push(convertido);
                }
            }
            None => {
                eprintln!(
                    "[record-it] a conversão de {} para {} falhou ou foi recusada; o WAV de prova fica guardado.",
                    pedido.caminho.display(),
                    pedido.formato
                );
            }
        }
    }
}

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

/// Descobre o binário `ffmpeg` embutido (decisão D3) — ver
/// [`radio_core::ffmpeg::descobrir_ffmpeg`]. Sem o binário embutido,
/// cai para o PATH com um aviso em log (uma vez por processo); sem
/// ffmpeg em lado nenhum, devolve `None` e quem chama guarda o WAV
/// como prova — nunca falha em silêncio.
fn caminho_ffmpeg() -> Option<PathBuf> {
    let descoberto = radio_core::ffmpeg::descobrir_ffmpeg()?;
    static AVISO_PATH: AtomicBool = AtomicBool::new(false);
    let embutido = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|d| d.to_path_buf()))
        .and_then(|dir| radio_core::ffmpeg::descobrir_ffmpeg_em(None, Some(&dir), &[]));
    if embutido.is_none() && !AVISO_PATH.swap(true, Ordering::SeqCst) {
        eprintln!(
            "[record-it] aviso: ffmpeg embutido não encontrado; a usar o ffmpeg do PATH ({})",
            descoberto.display()
        );
    }
    Some(descoberto)
}

/// Converte um segmento WAV fechado para o formato de entrega
/// (mp3/aac/opus) com o `ffmpeg` embutido. O WAV original fica guardado
/// (é a prova). Devolve o caminho do ficheiro convertido, ou `None`
/// quando o `ffmpeg` não existe ou a conversão falha.
///
/// Nunca escreve por cima de um ficheiro convertido que já exista:
/// se o destino já existir, regista o aviso em log e devolve `None`
/// sem tocar no ficheiro (AU-B17) — o destino pode ser a prova de
/// uma conversão anterior.
pub fn converter_segmento(wav: &Path, formato: &str, bitrate_kbps: u32) -> Option<PathBuf> {
    let (codec, extensao) = match formato {
        "mp3" => ("libmp3lame", "mp3"),
        "aac" => ("aac", "aac"),
        "opus" => ("libopus", "opus"),
        _ => return None,
    };
    let saida = wav.with_extension(extensao);
    if saida.exists() {
        eprintln!(
            "[record-it] conversão recusada: {} já existe; não se escreve por cima de um ficheiro convertido.",
            saida.display()
        );
        return None;
    }
    let Some(ffmpeg) = caminho_ffmpeg() else {
        eprintln!(
            "[record-it] aviso: ffmpeg embutido não encontrado (nem no PATH); o segmento {} fica só em WAV.",
            wav.display()
        );
        return None;
    };
    let mut comando = std::process::Command::new(ffmpeg);
    sem_janela(&mut comando);
    let estado = comando
        .arg("-nostdin")
        .arg("-v")
        .arg("error")
        .arg("-i")
        .arg(wav)
        .arg("-c:a")
        .arg(codec)
        .arg("-b:a")
        .arg(format!("{bitrate_kbps}k"))
        .arg(&saida)
        .stdin(std::process::Stdio::null())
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
    /// Amostras descartadas pelo callback por o anel estar cheio
    /// (contador atómico, sem lock no caminho de áudio).
    descartadas: Arc<AtomicU64>,
    /// Emissor da fila de conversão (thread separada, AU-A15).
    conversao_tx: Option<std::sync::mpsc::Sender<PedidoConversao>>,
    thread_conversao: Option<JoinHandle<()>>,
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
            descartadas: Arc::new(AtomicU64::new(0)),
            conversao_tx: None,
            thread_conversao: None,
            dispositivo: None,
        }
    }

    pub fn a_gravar(&self) -> bool {
        self.thread.is_some()
    }

    /// Amostras descartadas nesta sessão por o anel estar cheio
    /// (a conversão ou a escrita não acompanharam a captura).
    pub fn amostras_descartadas(&self) -> u64 {
        self.descartadas.load(Ordering::Relaxed)
    }

    /// Limpa as listas da sessão anterior. Uma sessão nova começa
    /// sempre vazia: parar a 2.ª gravação já não volta a listar os
    /// segmentos da 1.ª (AU-M24).
    fn limpar_listas_da_sessao(&mut self) {
        if let Ok(mut lista) = self.segmentos.lock() {
            lista.clear();
        }
        if let Ok(mut lista) = self.convertidos.lock() {
            lista.clear();
        }
        self.descartadas.store(0, Ordering::Relaxed);
    }

    /// Arranca a captura. `fonte` é "loopback" ou "entrada".
    /// "mix_interno"/"ambas" são recusadas: o mix bus grava-se no
    /// Play It! (`motor_gravar_mix`).
    pub fn iniciar(&mut self, config: ConfigCaptura) -> Result<String, String> {
        if self.thread.is_some() {
            return Err("Já existe uma gravação em curso.".to_string());
        }
        // DOC-C1: no Windows, o cpal NÃO expõe o loopback WASAPI —
        // `capturar()` cairia em `default_input_device()` e, com
        // microfone presente, a fonte "loopback" gravaria o
        // MICROFONE sem aviso (e o ficheiro chamar-se-ia
        // `*_loopback.wav`). A fonte é recusada aqui, antes de
        // tocar em qualquer dispositivo; a UI esconde-a no Windows.
        // O caminho Windows é o botão "Gravar mix" do Play It!.
        #[cfg(target_os = "windows")]
        if config.fonte == "loopback" {
            return Err("Loopback indisponível no Windows — o cpal não \
                 expõe o loopback WASAPI. Grave o mix no Play It! \
                 (botão \"Gravar mix\")."
                .to_string());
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
        // Sessão nova, listas vazias (AU-M24): nada da sessão
        // anterior volta a ser listado.
        self.limpar_listas_da_sessao();
        // Thread de conversão (fila separada, AU-A15): a conversão
        // de um segmento fechado nunca atrasa a drenagem da captura.
        let (conversao_tx, conversao_rx) = std::sync::mpsc::channel::<PedidoConversao>();
        let convertidos_conv = Arc::clone(&self.convertidos);
        let handle_conversao = std::thread::Builder::new()
            .name("record-it-conversao".to_string())
            .spawn(move || thread_conversao(conversao_rx, convertidos_conv))
            .map_err(|e| format!("não foi possível arrancar a thread de conversão: {e}"))?;

        let (tx, rx) = std::sync::mpsc::channel::<Result<(String, u32, u16), String>>();
        let parar = Arc::clone(&self.parar);
        let segmentos = Arc::clone(&self.segmentos);
        let gravador_arc = Arc::clone(&self.gravador);
        let descartadas = Arc::clone(&self.descartadas);
        let conversao_tx_captura = conversao_tx.clone();
        let handle = match std::thread::Builder::new()
            .name("record-it-captura".to_string())
            .spawn(move || {
                // Se a captura falhar ANTES de informar o dispositivo,
                // o erro tem de chegar a `iniciar` pelo canal — senão
                // ele esperaria 10 s e devolveria "tempo esgotado".
                if let Err(e) = capturar(
                    config,
                    parar,
                    segmentos,
                    gravador_arc,
                    conversao_tx_captura,
                    descartadas,
                    &tx,
                ) {
                    let _ = tx.send(Err(e.clone()));
                    eprintln!("[record-it] thread de captura terminou com erro: {e}");
                }
            }) {
            Ok(handle) => handle,
            Err(e) => {
                drop(conversao_tx);
                let _ = handle_conversao.join();
                return Err(format!(
                    "não foi possível arrancar a thread de captura: {e}"
                ));
            }
        };

        match rx.recv_timeout(Duration::from_secs(10)) {
            Ok(Ok((nome, taxa, canais))) => {
                self.thread = Some(handle);
                self.conversao_tx = Some(conversao_tx);
                self.thread_conversao = Some(handle_conversao);
                self.dispositivo = Some(nome.clone());
                Ok(format!(
                    "gravação a correr a partir de {nome} ({taxa} Hz, {canais} canais)"
                ))
            }
            Ok(Err(e)) => {
                let _ = handle.join();
                drop(conversao_tx);
                let _ = handle_conversao.join();
                Err(e)
            }
            Err(_) => {
                self.parar.store(true, Ordering::Relaxed);
                let _ = handle.join();
                self.parar.store(false, Ordering::Relaxed);
                drop(conversao_tx);
                let _ = handle_conversao.join();
                Err("tempo esgotado a abrir o dispositivo de entrada".to_string())
            }
        }
    }

    /// Para a captura, fecha o segmento atual (com SHA-256) e
    /// devolve os segmentos gravados nesta sessão. As listas são
    /// esvaziadas ao devolver (AU-M24): um segundo `parar` — ou a
    /// sessão seguinte — já não volta a listar estes segmentos. A
    /// thread de conversão é esperada antes de devolver, para os
    /// ficheiros convertidos da sessão estarem completos.
    pub fn parar(&mut self) -> Result<Vec<SegmentoGravacao>, String> {
        self.parar.store(true, Ordering::Relaxed);
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
        self.parar.store(false, Ordering::Relaxed);
        // Fechar a fila de conversão e esperar que a thread termine
        // as conversões pendentes (o WAV de prova já está fechado;
        // a conversão é só o ficheiro de entrega).
        if let Some(tx) = self.conversao_tx.take() {
            drop(tx);
        }
        if let Some(handle) = self.thread_conversao.take() {
            let _ = handle.join();
        }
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
            .map(|mut lista| std::mem::take(&mut *lista))
            .map_err(|_| "Segmentos bloqueados.".to_string())
    }

    /// Ficheiros convertidos (mp3/aac/opus) nesta sessão. Esvazia a
    /// lista ao devolver (AU-M24): cada sessão lista só os seus.
    pub fn convertidos(&self) -> Vec<PathBuf> {
        self.convertidos
            .lock()
            .map(|mut lista| std::mem::take(&mut *lista))
            .unwrap_or_default()
    }
}

/// Corpo da thread de captura: cria o stream de entrada (e é dona
/// dele), informa o dispositivo/taxa/canais e grava até parar.
fn capturar(
    config: ConfigCaptura,
    parar: Arc<AtomicBool>,
    segmentos: Arc<Mutex<Vec<SegmentoGravacao>>>,
    gravador_arc: Arc<Mutex<Option<Gravador>>>,
    conversao_tx: std::sync::mpsc::Sender<PedidoConversao>,
    descartadas: Arc<AtomicU64>,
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
                 no Windows, o loopback não está disponível (o cpal não expõe o \
                 loopback WASAPI) — grave o mix no Play It! (botão \"Gravar mix\")."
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

    // O Gravador do radio-core (WAV, com SHA-256 no fecho). A
    // fonte vai para o nome do ficheiro (`*_loopback.wav` ou
    // `*_entrada.wav`, AU-M23) — nada de rótulo fixo.
    let gravador = Gravador::novo(
        radio_core::ConfigGravacao {
            sample_rate: taxa,
            channels: canais,
            corte_ms: config.corte_ms,
            pasta: config.pasta.clone(),
            fonte: config.fonte.clone(),
        },
        Box::new(RelogioSistema::default()),
    );
    if let Ok(mut g) = gravador_arc.lock() {
        *g = Some(gravador);
    }

    // O Anel entre o callback de entrada e esta thread. O callback
    // SÓ empurra amostras; se o anel estiver cheio, o que não couber
    // é contado (atómico, sem lock) e registado em log pela thread
    // de captura — nunca descartado em silêncio (AU-A15).
    let anel = Arc::new(RingBuffer::novo(1 << 18));
    let erro_cb = |err| eprintln!("[record-it] erro no stream de entrada: {err}");
    // Conversão I16/U16 → f32 sem alocar no callback (AU-B17): o
    // buffer é pré-alocado fora do callback e reutilizado por
    // bocados; o callback nunca faz `resize()`.
    const TAM_BUFFER_CONVERSAO: usize = 1 << 16;
    let stream = match formato {
        cpal::SampleFormat::F32 => {
            let anel_cb = Arc::clone(&anel);
            let descartadas_cb = Arc::clone(&descartadas);
            dispositivo
                .build_input_stream(
                    &stream_config,
                    move |dados: &[f32], _: &cpal::InputCallbackInfo| {
                        let aceites = anel_cb.empurrar(dados);
                        if aceites < dados.len() {
                            descartadas_cb
                                .fetch_add((dados.len() - aceites) as u64, Ordering::Relaxed);
                        }
                    },
                    erro_cb,
                    None,
                )
                .map_err(|e| format!("não foi possível abrir o stream de entrada: {e}"))?
        }
        cpal::SampleFormat::I16 => {
            let anel_cb = Arc::clone(&anel);
            let descartadas_cb = Arc::clone(&descartadas);
            let mut temp: Vec<f32> = vec![0.0; TAM_BUFFER_CONVERSAO];
            dispositivo
                .build_input_stream(
                    &stream_config,
                    move |dados: &[i16], _: &cpal::InputCallbackInfo| {
                        for bocado in dados.chunks(temp.len()) {
                            for (saida, entrada) in temp.iter_mut().zip(bocado.iter()) {
                                *saida = *entrada as f32 / i16::MAX as f32;
                            }
                            let aceites = anel_cb.empurrar(&temp[..bocado.len()]);
                            if aceites < bocado.len() {
                                descartadas_cb
                                    .fetch_add((bocado.len() - aceites) as u64, Ordering::Relaxed);
                            }
                        }
                    },
                    erro_cb,
                    None,
                )
                .map_err(|e| format!("não foi possível abrir o stream de entrada: {e}"))?
        }
        cpal::SampleFormat::U16 => {
            let anel_cb = Arc::clone(&anel);
            let descartadas_cb = Arc::clone(&descartadas);
            let mut temp: Vec<f32> = vec![0.0; TAM_BUFFER_CONVERSAO];
            dispositivo
                .build_input_stream(
                    &stream_config,
                    move |dados: &[u16], _: &cpal::InputCallbackInfo| {
                        for bocado in dados.chunks(temp.len()) {
                            for (saida, entrada) in temp.iter_mut().zip(bocado.iter()) {
                                *saida = (*entrada as f32 / u16::MAX as f32) * 2.0 - 1.0;
                            }
                            let aceites = anel_cb.empurrar(&temp[..bocado.len()]);
                            if aceites < bocado.len() {
                                descartadas_cb
                                    .fetch_add((bocado.len() - aceites) as u64, Ordering::Relaxed);
                            }
                        }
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

    // Drenar o anel para o Gravador até parar. A conversão de um
    // segmento fechado vai para a fila da thread de conversão —
    // nunca corre aqui dentro (AU-A15). As amostras descartadas por
    // o anel estar cheio são registadas em log (no máximo uma linha
    // por segundo, para não inundar o log).
    let mut temp: Vec<f32> = vec![0.0; 4096 * canais as usize];
    let mut descartadas_avisadas: u64 = 0;
    let mut ultimo_aviso_ms: u64 = 0;
    loop {
        if parar.load(Ordering::Relaxed) {
            break;
        }
        let total_descartadas = descartadas.load(Ordering::Relaxed);
        if total_descartadas > descartadas_avisadas {
            let agora = agora_ms();
            if agora.saturating_sub(ultimo_aviso_ms) >= 1000 {
                eprintln!(
                    "[record-it] ATENÇÃO: {} amostras descartadas na captura \
                     (o anel de ~3 s encheu — a drenagem não acompanhou o \
                     dispositivo; há buracos na prova). Total descartado: {}.",
                    total_descartadas - descartadas_avisadas,
                    total_descartadas
                );
                descartadas_avisadas = total_descartadas;
                ultimo_aviso_ms = agora;
            }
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
                        // Corte: o segmento fechado vai para a fila
                        // de conversão (thread separada); a drenagem
                        // continua sem esperar pela conversão.
                        if config.formato != "wav" {
                            let _ = conversao_tx.send(PedidoConversao {
                                caminho: segmento.caminho.clone(),
                                formato: config.formato.clone(),
                                bitrate_kbps: config.bitrate_kbps,
                            });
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
    // No fim, avisar do total descartado (se houve descartes depois
    // do último aviso).
    let total_descartadas = descartadas.load(Ordering::Relaxed);
    if total_descartadas > descartadas_avisadas {
        eprintln!(
            "[record-it] ATENÇÃO: no total, {total_descartadas} amostras foram descartadas nesta sessão."
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn iniciar_sem_dispositivo_de_entrada_da_erro_honesto() {
        // No Windows, nem sequer enumerar dispositivos: num runner
        // sem placa de som, qualquer toque no WASAPI pelo cpal pode
        // derrubar o processo de testes com STATUS_ACCESS_VIOLATION
        // (runs #5 e #6 do CI). O caminho de erro honesto do `iniciar`
        // é coberto no Linux.
        #[cfg(target_os = "windows")]
        {
            return;
        }
        // Este VM não tem dispositivos de entrada: a captura tem de
        // falhar com uma mensagem clara (e não fingir que gravou).
        let dispositivos = dispositivos_entrada();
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
    fn loopback_recusado_no_windows_com_erro_explicito() {
        // DOC-C1: no Windows, a fonte "loopback" é recusada antes
        // de tocar em qualquer dispositivo — nunca grava o
        // microfone a fingir que é o mix. Fora do Windows, o
        // loopback é válido e a recusa não acontece (o erro, se
        // houver, é outro — ex.: sem dispositivo neste VM).
        let mut captura = Captura::novo();
        let config = ConfigCaptura {
            fonte: "loopback".to_string(),
            dispositivo: None,
            formato: "wav".to_string(),
            bitrate_kbps: 128,
            corte_ms: 900_000,
            pasta: std::env::temp_dir().join("record_it_teste_loopback_windows"),
        };
        #[cfg(target_os = "windows")]
        {
            let erro = captura
                .iniciar(config)
                .expect_err("loopback no Windows devia ser recusado");
            assert!(
                erro.contains("Loopback indisponível no Windows"),
                "erro: {erro}"
            );
            assert!(erro.contains("Play It!"), "erro: {erro}");
            assert!(!captura.a_gravar());
        }
        #[cfg(not(target_os = "windows"))]
        {
            // Só afirmar sem dispositivo (como o teste
            // `iniciar_sem_dispositivo_de_entrada_da_erro_honesto`):
            // com dispositivo, `iniciar` arrancaria a captura.
            if dispositivos_entrada().is_empty() {
                let erro = captura
                    .iniciar(config)
                    .expect_err("sem dispositivo, a captura devia falhar");
                assert!(
                    !erro.contains("indisponível no Windows"),
                    "o loopback fora do Windows não pode ser recusado: {erro}"
                );
            }
        }
    }

    #[test]
    fn converter_segmento_recusa_escrever_por_cima_do_existente() {
        // AU-B17: se o ficheiro convertido já existir, a conversão
        // é recusada (com aviso em log) e o ficheiro fica intacto.
        let wav = Path::new(env!("CARGO_MANIFEST_DIR")).join("../fixtures/audio/musica-teste.wav");
        let dir = std::env::temp_dir().join("record_it_teste_converter_existente");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("criar pasta de teste");
        let copia = dir.join("musica-teste.wav");
        std::fs::copy(&wav, &copia).expect("copiar o WAV de teste");
        let destino = dir.join("musica-teste.mp3");
        std::fs::write(&destino, b"ficheiro-convertido-anterior").unwrap();
        assert!(converter_segmento(&copia, "mp3", 128).is_none());
        assert_eq!(
            std::fs::read(&destino).unwrap(),
            b"ficheiro-convertido-anterior",
            "o ficheiro convertido anterior não pode ser apagado por cima"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn parar_sem_sessao_devolve_vazio_e_nao_repete() {
        // AU-M24: sem sessão, parar devolve vazio — e nunca repete
        // segmentos de uma sessão anterior (as listas são tomadas,
        // não clonadas).
        let mut captura = Captura::novo();
        assert!(captura.parar().expect("parar sem sessão").is_empty());
        assert!(captura.parar().expect("segundo parar").is_empty());
        assert!(captura.convertidos().is_empty());
        assert_eq!(captura.amostras_descartadas(), 0);
    }

    #[test]
    fn caminho_ffmpeg_encontra_o_do_path() {
        // Descoberta embutida (D3): sem binário embutido neste
        // ambiente, cai para o ffmpeg do PATH com aviso em log.
        let caminho = caminho_ffmpeg().expect("o ffmpeg do PATH devia ser encontrado");
        assert!(
            caminho.is_file(),
            "o ffmpeg descoberto devia existir: {}",
            caminho.display()
        );
        assert_eq!(
            caminho.file_stem().and_then(|n| n.to_str()),
            Some("ffmpeg"),
            "o binário descoberto devia chamar-se ffmpeg (ffmpeg.exe no Windows)"
        );
    }

    #[test]
    fn converter_segmento_wav_para_mp3_com_ffmpeg() {
        // Um WAV real de 2 s (o fixture deste repositório, em
        // `fixtures/audio/`) convertido para MP3.
        let wav = Path::new(env!("CARGO_MANIFEST_DIR")).join("../fixtures/audio/musica-teste.wav");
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

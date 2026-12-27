use crate::{
    config::{Voice, executable, expand},
    process::{self, Group},
    store::{Project, clean, cut},
};
use anyhow::{Context, Result, bail, ensure};
use std::{path::Path, process::Stdio, time::Duration};
use tokio::{
    io::AsyncReadExt,
    sync::{mpsc, oneshot},
    task::JoinHandle,
};
const RATE: usize = 16000;
#[derive(Debug)]
pub enum Sound {
    Level { volume: u8, seconds: u64 },
    Preview(String),
    Decoding,
    Done(Result<String>),
}
pub struct Dictation {
    pub events: mpsc::UnboundedReceiver<Sound>,
    finish: Option<oneshot::Sender<()>>,
    worker: JoinHandle<()>,
}
impl Drop for Dictation {
    fn drop(&mut self) {
        self.worker.abort();
    }
}
impl Dictation {
    pub fn start(v: &Voice, p: &Project) -> Result<Self> {
        ensure!(cfg!(feature = "voz"), "Este binario se compiló sin voz.");
        ensure!(
            expand(&v.modelo).is_file(),
            "Falta el modelo de voz en {}",
            v.modelo.display()
        );
        let (send, events) = mpsc::unbounded_channel();
        let (end, mut stop) = oneshot::channel();
        let v = v.clone();
        let p = p.clone();
        let worker = tokio::spawn(async move {
            let result = async {
                let frames = record(&v, &p, &mut stop, Some(&send)).await?;
                let _ = send.send(Sound::Decoding);
                tokio::task::spawn_blocking(move || recognize(&v, &p, &frames, false)).await?
            }
            .await;
            let _ = send.send(Sound::Done(result));
        });
        Ok(Self {
            events,
            finish: Some(end),
            worker,
        })
    }
    pub fn stop(&mut self) {
        if let Some(end) = self.finish.take() {
            let _ = end.send(());
        }
    }
}

pub fn info(v: &Voice) -> String {
    let yes = |ok: bool| if ok { "disponible" } else { "falta" };
    format!(
        "Whisper · {}\nModelo final · {}  {}\nModelo rápido · {}  {}\nSilero · {} (opcional)\nFFmpeg · {}\nEntrada · {} / {} · canal {} de {}\nMáximo · {} s · {}",
        yes(cfg!(feature = "voz")),
        yes(expand(&v.modelo).is_file()),
        v.modelo.display(),
        yes(expand(&v.rapido).is_file()),
        v.rapido.display(),
        yes(expand(&v.vad).is_file()),
        yes(executable(Path::new("ffmpeg")).is_some()),
        v.backend,
        v.fuente,
        v.canal,
        v.canales,
        v.segundos,
        if v.enviar {
            "envío automático"
        } else {
            "revisar antes de enviar"
        }
    )
}

pub async fn hints(p: &Project) -> String {
    let branch = async {
        let mut cmd = process::command(Path::new("git"), &p.root).ok()?;
        cmd.args(["symbolic-ref", "--short", "HEAD"]);
        let reply = process::capture(cmd, 3, 150).await.ok()?;
        reply.status.success().then(|| clean(reply.stdout.trim()))
    }
    .await
    .unwrap_or_default();
    format!(
        "Español de México. Programación, Rust, Git, Cargo, pruebas, compilar. Proyecto {}. Rama {}.",
        cut(&p.name, 80),
        branch
    )
}

type Sender = mpsc::UnboundedSender<Sound>;
fn dshow_name(list: &str) -> Option<&str> {
    list.lines().find_map(|line| {
        let (_, right) = line.split_once('"')?;
        let (name, kind) = right.split_once('"')?;
        (!name.trim().is_empty() && kind.trim_start().starts_with("(audio)")).then_some(name)
    })
}

// FFmpeg prints the DirectShow device inventory to stderr, then exits with
// an error for the dummy input. This is only run during explicit capture.
async fn dshow_input(source: &str, p: &Project) -> Result<String> {
    if source != "default" {
        return Ok(format!(
            "audio={}",
            source.strip_prefix("audio=").unwrap_or(source)
        ));
    }
    let mut probe = process::command(Path::new("ffmpeg"), &p.root)?;
    probe.args([
        "-nostdin",
        "-hide_banner",
        "-list_devices",
        "true",
        "-f",
        "dshow",
        "-i",
        "dummy",
    ]);
    let out = process::capture(probe, 6, 12000).await?;
    let device = dshow_name(&out.stderr).context("No encontré una entrada de audio. Revisa el permiso de micrófono en Windows o indica voz.fuente.")?;
    Ok(format!("audio={device}"))
}

async fn record(
    v: &Voice,
    p: &Project,
    stop: &mut oneshot::Receiver<()>,
    send: Option<&Sender>,
) -> Result<Vec<f32>> {
    let order = match v.backend.as_str() {
        "pulse" => vec!["pulse"],
        "alsa" => vec!["alsa"],
        "dshow" => vec!["dshow"],
        _ if cfg!(windows) => vec!["dshow"],
        _ => vec!["pulse", "alsa"],
    };
    let mut errors = vec![];
    for backend in order {
        let source = if backend == "dshow" {
            dshow_input(&v.fuente, p).await?
        } else {
            v.fuente.clone()
        };
        let mut cmd = process::command(Path::new("ffmpeg"), &p.root)?;
        cmd.args([
            "-nostdin",
            "-v",
            "error",
            "-f",
            backend,
            "-ac",
            &v.canales.to_string(),
            "-i",
            &source,
            "-af",
            &format!("pan=mono|c0=c{}", v.canal - 1),
            "-ar",
            "16000",
            "-ac",
            "1",
            "-f",
            "s16le",
            "pipe:1",
        ])
        .stderr(Stdio::null());
        let mut group = Group(cmd.spawn()?);
        let mut input = group
            .0
            .stdout
            .take()
            .context("No pude abrir el canal de audio")?;
        let mut buf = [0u8; 3200];
        let mut samples = Vec::new();
        let mut peak = 0f32;
        let mut voiced = 0;
        let mut last_voice = 0;
        let mut last_partial = 0;
        let mut partial: Option<JoinHandle<()>> = None;
        let mut low = None;
        let max = RATE
            * (if send.is_some() {
                v.segundos as usize
            } else {
                1
            });
        let deadline = tokio::time::Instant::now() + Duration::from_secs((max / RATE) as u64 + 3);
        loop {
            if samples.len() >= max {
                return Ok(samples);
            }
            let n = tokio::select! {
                _=&mut *stop=>return Ok(samples),
                _=tokio::time::sleep_until(deadline)=>return Ok(samples),
                result=tokio::time::timeout(Duration::from_secs(3),input.read(&mut buf))=>{
                    match result{
                        Ok(Ok(n))=>n,
                        _=>0
                    }
                }
            };
            if n == 0 {
                if !samples.is_empty() {
                    bail!(
                        "Se interrumpió la entrada {backend}. Conecta el micrófono y vuelve a intentar."
                    )
                }
                errors.push(backend);
                break;
            }
            for &b in &buf[..n] {
                if let Some(lo) = low.take() {
                    let sample = i16::from_le_bytes([lo, b]) as f32 / 32768.;
                    peak = peak.max(sample.abs());
                    samples.push(sample);
                } else {
                    low = Some(b)
                }
            }
            if peak > 0.026 {
                voiced += n / 2;
                last_voice = samples.len();
            }
            if let Some(tx) = send {
                let _ = tx.send(Sound::Level {
                    volume: (peak.sqrt() * 15.).min(10.) as u8,
                    seconds: (samples.len() / RATE) as u64,
                });
                if v.enviar && voiced > RATE / 3 && samples.len() - last_voice > RATE * 2 {
                    return Ok(samples);
                }
                if v.parciales
                    && samples.len() > last_partial + RATE * 2
                    && partial.as_ref().is_none_or(JoinHandle::is_finished)
                    && expand(&v.rapido).is_file()
                {
                    last_partial = samples.len();
                    let snippet = samples[samples.len().saturating_sub(RATE * 9)..].to_vec();
                    let v = v.clone();
                    let p = p.clone();
                    let tx = tx.clone();
                    partial = Some(tokio::task::spawn_blocking(move || {
                        if let Ok(text) = recognize(&v, &p, &snippet, true) {
                            let _ = tx.send(Sound::Preview(text));
                        }
                    }));
                }
            }
            peak = 0.;
        }
    }
    bail!(
        "No pude abrir el micrófono con {}. Revisa la fuente de audio y el permiso de micrófono del sistema.",
        errors.join(" ni ")
    )
}

pub async fn check_mic(v: &Voice, p: &Project) -> Result<String> {
    let (_end, mut stop) = oneshot::channel();
    let samples = record(v, p, &mut stop, None).await?;
    let peak = level(&samples)?;
    Ok(format!("Entrada activa · pico de {:.0} %", peak * 100.))
}
fn level(samples: &[f32]) -> Result<f32> {
    ensure!(samples.len() >= RATE / 5, "El dictado fue demasiado corto.");
    let peak = samples.iter().fold(0f32, |s, &x| s.max(x.abs()));
    ensure!(
        peak > 0.0001,
        "La entrada está en silencio. Revisa el micrófono y el canal."
    );
    Ok(peak)
}

#[cfg(feature = "voz")]
fn recognize(v: &Voice, p: &Project, samples: &[f32], partial: bool) -> Result<String> {
    use whisper_rs::{
        FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters, WhisperVadContext,
        WhisperVadContextParams, WhisperVadParams,
    };
    level(samples)?;
    whisper_rs::install_logging_hooks();
    let detector = expand(&v.vad);
    if !partial && detector.is_file() {
        let mut params = WhisperVadContextParams::default();
        params.set_n_threads(1);
        params.set_use_gpu(false);
        let mut vad = WhisperVadContext::new(
            detector.to_str().context("Ruta de Silero inválida")?,
            params,
        )?;
        let mut segments = vad.segments_from_samples(WhisperVadParams::new(), samples)?;
        ensure!(
            segments.next().is_some(),
            "Hubo audio, pero no detecté voz."
        );
    }
    let model = expand(if partial { &v.rapido } else { &v.modelo });
    let mut context = WhisperContextParameters::default();
    context.use_gpu(false);
    let w = WhisperContext::new_with_params(
        model.to_str().context("Ruta de Whisper inválida")?,
        context,
    )
    .with_context(|| format!("No pude cargar {}", model.display()))?;
    let mut state = w.create_state()?;
    let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
    params.set_n_threads(if partial { 3 } else { 6 });
    params.set_language(Some("es"));
    params.set_translate(false);
    params.set_no_context(true);
    params.set_no_timestamps(true);
    params.set_print_progress(false);
    params.set_print_realtime(false);
    params.set_print_special(false);
    params.set_print_timestamps(false);
    params.set_temperature(0.);
    params.set_temperature_inc(0.);
    let prompt = tokio::runtime::Handle::current().block_on(hints(p));
    params.set_initial_prompt(&prompt);
    state.full(params, samples)?;
    let words = state
        .as_iter()
        .filter(|s| s.no_speech_probability() < 0.8)
        .map(|s| s.to_string())
        .collect::<String>();
    let text = clean(words.trim());
    ensure!(
        !text.is_empty(),
        "Hubo audio, pero no entendí las palabras. Repite el dictado."
    );
    Ok(text)
}
#[cfg(not(feature = "voz"))]
fn recognize(_v: &Voice, _p: &Project, _s: &[f32], _partial: bool) -> Result<String> {
    bail!("El binario no incluye Whisper.")
}

#[cfg(feature = "voz")]
pub async fn wav(v: &Voice, p: &Project, file: &Path) -> Result<String> {
    let v = v.clone();
    let p = p.clone();
    let file = file.to_owned();
    tokio::task::spawn_blocking(move || {
        let reader = hound::WavReader::open(&file)
            .with_context(|| format!("No pude leer {}", file.display()))?;
        let spec = reader.spec();
        ensure!(
            spec.sample_rate == RATE as u32
                && spec.sample_format == hound::SampleFormat::Int
                && spec.bits_per_sample == 16,
            "Usa WAV PCM de 16 bits a 16 kHz."
        );
        ensure!(v.canal <= spec.channels, "El WAV no tiene el canal elegido");
        ensure!(
            reader.duration() <= 600 * RATE as u32,
            "El WAV supera 10 minutos"
        );
        let samples = reader
            .into_samples::<i16>()
            .skip(v.canal as usize - 1)
            .step_by(spec.channels as usize)
            .map(|s| s.map(|x| x as f32 / 32768.))
            .collect::<Result<Vec<_>, _>>()?;
        recognize(&v, &p, &samples, false)
    })
    .await?
}
#[cfg(not(feature = "voz"))]
pub async fn wav(_v: &Voice, _p: &Project, _file: &Path) -> Result<String> {
    bail!("Compila con la función voz.")
}
/// Dictation can only submit a fresh, plain, local chat message.
pub fn may_send(text: &str, enabled: bool, empty: bool, local: bool) -> bool {
    enabled
        && empty
        && local
        && text.split_whitespace().count() >= 3
        && !text.trim_start().starts_with(['/', '!', '>', '$'])
        && !text.contains(['\n', '\r'])
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn directshow_elige_audio_y_no_el_nombre_alternativo_o_la_camara() {
        let list = r#"[dshow @ 1] "Cámara" (video)
[dshow @ 1]   Alternative name "@device_123"
[dshow @ 1] "Micrófono (USB)" (audio)
[dshow @ 1] "Entrada de línea" (audio)"#;
        assert_eq!(dshow_name(list), Some("Micrófono (USB)"));
        assert_eq!(dshow_name("sin dispositivos"), None);
    }
    #[test]
    fn solo_dictado_normal() {
        for s in [
            "sí",
            "hola Neo",
            " /gga revisa todo",
            "!cargo test todo",
            "ayuda\n/cerrar",
            "$ rm archivo",
        ] {
            assert!(!may_send(s, true, true, true));
        }
        let s = "prueba este programa";
        assert!(may_send(s, true, true, true));
        assert!(!may_send(s, false, true, true));
        assert!(!may_send(s, true, false, true));
        assert!(!may_send(s, true, true, false));
    }
    #[test]
    fn silencio_y_corto_son_errores_distintos() {
        assert_ne!(
            level(&[]).unwrap_err().to_string(),
            level(&vec![0.; RATE]).unwrap_err().to_string()
        );
    }
}

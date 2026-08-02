use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Instant;

use whisper_rs::{
    FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters, WhisperVadContext,
    WhisperVadContextParams, WhisperVadParams,
};

#[derive(Debug, Clone)]
pub struct TranscriptionResult {
    pub text: String,
    pub elapsed: std::time::Duration,
}

#[derive(Debug, Clone)]
pub struct WhisperOpts {
    pub language: String,
    pub translate: bool,
    pub vad: bool,
}

impl Default for WhisperOpts {
    fn default() -> Self {
        Self {
            language: "pt".into(),
            translate: false,
            vad: false,
        }
    }
}

pub struct WhisperEngine {
    ctx: Arc<Mutex<WhisperContext>>,
    model_path: PathBuf,
}

impl WhisperEngine {
    pub fn new(model_path: impl AsRef<std::path::Path>) -> Result<Self, whisper_rs::WhisperError> {
        let mp = model_path.as_ref().to_path_buf();
        let params = WhisperContextParameters::default();
        let ctx = WhisperContext::new_with_params(&mp, params)?;
        Ok(Self {
            ctx: Arc::new(Mutex::new(ctx)),
            model_path: mp,
        })
    }

    pub fn transcribe(
        &self,
        samples: &[f32],
        opts: WhisperOpts,
    ) -> Result<TranscriptionResult, whisper_rs::WhisperError> {
        let samples = if opts.vad {
            let trimmed = vad_trim(&self.model_path, samples)?;
            if trimmed.is_empty() {
                samples.to_vec()
            } else {
                trimmed
            }
        } else {
            samples.to_vec()
        };

        let ctx = self.ctx.lock().expect("whisper context mutex envenenado");
        let mut state = ctx.create_state()?;

        let n_threads = thread::available_parallelism()
            .map(|n| n.get() as i32)
            .unwrap_or(4);

        let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
        params.set_language(Some(&opts.language));
        params.set_translate(opts.translate);
        params.set_n_threads(n_threads);
        params.set_no_timestamps(true);

        let start = Instant::now();
        state.full(params, &samples)?;
        let elapsed = start.elapsed();

        let n_segments = state.full_n_segments();
        let mut text = String::new();
        for i in 0..n_segments {
            if let Some(seg) = state.get_segment(i) {
                if let Ok(t) = seg.to_str_lossy() {
                    text.push_str(&t);
                }
            }
        }
        text = text.trim().to_string();
        Ok(TranscriptionResult { text, elapsed })
    }
}

/// Trima silêncio das pontas usando o VAD embutido do whisper.cpp.
/// Retorna os samples das janelas de fala concatenados, ou Vec vazio se não houver fala.
///
/// O VAD usa um modelo próprio (Silero VAD), separado do modelo de transcrição.
fn vad_trim(
    _model_path: &std::path::Path,
    samples: &[f32],
) -> Result<Vec<f32>, whisper_rs::WhisperError> {
    const VAD_MODEL: &str = "ggml-silero-vad.bin";
    // Nome do arquivo no repositório HF ggml-org/whisper-vad (versão Silero 6.2).
    const VAD_MODEL_FILE: &str = "ggml-silero-v6.2.0.bin";

    let vad_model_path = if let Ok(p) = std::env::var("WHISPER_VAD_MODEL_PATH") {
        std::path::PathBuf::from(p)
    } else {
        let data_dir = dirs::data_local_dir().unwrap_or_else(|| std::path::PathBuf::from("."));
        data_dir
            .join("WhisperSpeech")
            .join("models")
            .join(VAD_MODEL)
    };

    if !vad_model_path.exists() {
        eprintln!("[!] Modelo VAD não encontrado em: {}", vad_model_path.display());
        eprintln!("    Faça o download manual:");
        eprintln!("    mkdir \"$env:LOCALAPPDATA\\WhisperSpeech\\models\" -Force");
        eprintln!(
            "    Invoke-WebRequest \"https://huggingface.co/ggml-org/whisper-vad/resolve/main/{}\" -OutFile \"{}\"",
            VAD_MODEL_FILE,
            vad_model_path.display()
        );
        return Err(whisper_rs::WhisperError::InitError);
    }

    let ctx_params = WhisperVadContextParams::default();
    let mut vad_ctx =
        WhisperVadContext::new(&vad_model_path.to_string_lossy(), ctx_params)?;

    let vad_params = WhisperVadParams::default();
    let segments = vad_ctx.segments_from_samples(vad_params, samples)?;

    let n = segments.num_segments();
    if n == 0 {
        return Ok(Vec::new());
    }

    let sr = crate::audio::TARGET_SAMPLE_RATE as f32;
    let mut trimmed = Vec::new();
    for idx in 0..n {
        let start_cs = segments.get_segment_start_timestamp(idx).unwrap_or(0.0);
        let end_cs = segments.get_segment_end_timestamp(idx).unwrap_or(0.0);
        // centiseconds (10ms) to sample index: cs * (1000/10) / 1000 * sr = cs * sr / 100
        let start_sample = (start_cs * sr / 100.0) as usize;
        let end_sample = (end_cs * sr / 100.0) as usize;
        let end_sample = end_sample.min(samples.len());
        if start_sample < end_sample {
            trimmed.extend_from_slice(&samples[start_sample..end_sample]);
        }
    }
    Ok(trimmed)
}

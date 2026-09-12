use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Instant;

use whisper_rs::{
    FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters, WhisperVadContext,
    WhisperVadContextParams, WhisperVadParams, WhisperVadSegments,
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
    pub initial_prompt: Option<String>,
}

impl Default for WhisperOpts {
    fn default() -> Self {
        Self {
            language: "pt".into(),
            translate: false,
            vad: false,
            initial_prompt: None,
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
        if let Some(prompt) = normalize_prompt(opts.initial_prompt) {
            params.set_initial_prompt(&prompt);
        }
        params.set_n_threads(n_threads);
        params.set_no_timestamps(true);

        let start = Instant::now();
        state.full(params, &samples)?;
        let elapsed = start.elapsed();

        let n_segments = state.full_n_segments();
        let segments = (0..n_segments).map(|i| {
            state
                .get_segment(i)
                .and_then(|seg| seg.to_str_lossy().ok().map(|c| c.into_owned()))
        });
        let text = collect_segment_text(segments);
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
        eprintln!(
            "[!] Modelo VAD não encontrado em: {}",
            vad_model_path.display()
        );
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
    let mut vad_ctx = WhisperVadContext::new(&vad_model_path.to_string_lossy(), ctx_params)?;

    let vad_params = WhisperVadParams::default();
    let segments = vad_ctx.segments_from_samples(vad_params, samples)?;

    let sr = crate::audio::TARGET_SAMPLE_RATE as f32;
    let trimmed = slice_segments(&vad_timestamps(&segments), samples, sr);
    Ok(trimmed)
}

fn vad_timestamps(segments: &WhisperVadSegments) -> Vec<(f32, f32)> {
    let n = segments.num_segments();
    (0..n)
        .map(|idx| {
            (
                segments.get_segment_start_timestamp(idx).unwrap_or(0.0),
                segments.get_segment_end_timestamp(idx).unwrap_or(0.0),
            )
        })
        .collect()
}

/// Filtra samples com base em timestamps VAD (centisegundos).
///
/// `segments`: pares (start_cs, end_cs) — cada cs = 10ms.
/// `samples`: áudio mono f32.
/// `sr`: sample rate.
pub fn slice_segments(segments: &[(f32, f32)], samples: &[f32], sr: f32) -> Vec<f32> {
    let mut trimmed = Vec::new();
    for &(start_cs, end_cs) in segments {
        let start_sample = (start_cs * sr / 100.0) as usize;
        let end_sample = ((end_cs * sr / 100.0) as usize).min(samples.len());
        if start_sample < end_sample {
            trimmed.extend_from_slice(&samples[start_sample..end_sample]);
        }
    }
    trimmed
}

/// Concatena segmentos de transcrição e trima whitespace.
pub fn collect_segment_text<I: IntoIterator<Item = Option<String>>>(segments: I) -> String {
    let mut text = String::new();
    for seg in segments {
        if let Some(t) = seg {
            text.push_str(&t);
        }
    }
    text.trim().to_string()
}

/// Normaliza um prompt opcional: devolve `None` para ausência, vazio ou só
/// whitespace; caso contrário devolve o texto trimado.
pub fn normalize_prompt(prompt: Option<String>) -> Option<String> {
    prompt
        .map(|p| p.trim().to_string())
        .filter(|p| !p.is_empty())
}

/// Lê `WHISPER_INITIAL_PROMPT` do ambiente e delega para [`normalize_prompt`].
pub fn initial_prompt_from_env() -> Option<String> {
    normalize_prompt(std::env::var("WHISPER_INITIAL_PROMPT").ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opts_default_is_pt_no_vad_no_translate() {
        let opts = WhisperOpts::default();
        assert_eq!(opts.language, "pt");
        assert!(!opts.translate);
        assert!(!opts.vad);
        assert_eq!(opts.initial_prompt, None);
    }

    #[test]
    fn normalize_prompt_none_for_absent() {
        assert_eq!(normalize_prompt(None), None);
    }

    #[test]
    fn normalize_prompt_none_for_empty_or_whitespace() {
        assert_eq!(normalize_prompt(Some(String::new())), None);
        assert_eq!(normalize_prompt(Some("   \t\n ".to_string())), None);
    }

    #[test]
    fn normalize_prompt_trims_text() {
        assert_eq!(
            normalize_prompt(Some("  Transcreva em pt-BR.  ".to_string())),
            Some("Transcreva em pt-BR.".to_string())
        );
    }

    #[test]
    fn slice_segments_empty_when_no_segments() {
        let result = slice_segments(&[], &[1.0, 2.0, 3.0], 16000.0);
        assert!(result.is_empty());
    }

    #[test]
    fn slice_segments_concat_in_order() {
        let samples: Vec<f32> = (0..1000).map(|i| i as f32).collect();
        let segments = [(0.0, 50.0), (100.0, 150.0)];
        let result = slice_segments(&segments, &samples, 100.0);
        assert_eq!(result.len(), 100);
        assert_eq!(result[0], 0.0);
        assert_eq!(result[49], 49.0);
        assert_eq!(result[50], 100.0);
    }

    #[test]
    fn slice_segments_clamps_end_to_len() {
        let samples = vec![1.0f32; 100];
        let segments = [(0.0, 200.0)];
        let result = slice_segments(&segments, &samples, 100.0);
        assert_eq!(result.len(), 100);
    }

    #[test]
    fn slice_segments_skips_invalid_ranges() {
        let samples = vec![1.0f32; 100];
        let segments = [(50.0, 30.0)]; // start > end
        let result = slice_segments(&segments, &samples, 100.0);
        assert!(result.is_empty());
    }

    #[test]
    fn slice_segments_centisecond_to_sample_conversion() {
        // 100 cs = 1s, with sr=16000 → 16000 samples
        let samples: Vec<f32> = (0..96000).map(|i| i as f32).collect();
        let segments = [(100.0, 200.0)]; // 1s to 2s
        let result = slice_segments(&segments, &samples, 16000.0);
        assert_eq!(result.len(), 16000);
        assert_eq!(result[0], 16000.0);
        assert_eq!(result[15999], 31999.0);
    }

    #[test]
    fn collect_segment_text_joins_and_trims() {
        let result =
            collect_segment_text([Some("  Olá,  ".to_string()), Some("mundo!  ".to_string())]);
        assert_eq!(result, "Olá,  mundo!");
    }

    #[test]
    fn collect_segment_text_ignores_none() {
        let result = collect_segment_text([Some("a".to_string()), None, Some("b".to_string())]);
        assert_eq!(result, "ab");
    }

    #[test]
    fn collect_segment_text_empty_when_all_none() {
        let result: String = collect_segment_text([None, None, None]);
        assert!(result.is_empty());
    }
}

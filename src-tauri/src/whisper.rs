use std::path::Path;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Instant;

use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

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
}

impl WhisperEngine {
    pub fn new(model_path: &Path) -> Result<Self, whisper_rs::WhisperError> {
        let params = WhisperContextParameters::default();
        let ctx = WhisperContext::new_with_params(model_path, params)?;
        Ok(Self {
            ctx: Arc::new(Mutex::new(ctx)),
        })
    }

    pub fn transcribe(
        &self,
        samples: &[f32],
        opts: WhisperOpts,
    ) -> Result<TranscriptionResult, whisper_rs::WhisperError> {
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
        state.full(params, samples)?;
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

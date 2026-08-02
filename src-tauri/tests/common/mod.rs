use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use whisper_speech_lib::whisper::WhisperEngine;

#[allow(dead_code)]
pub struct FixturePaths {
    pub whisper_model: PathBuf,
    pub vad_model: PathBuf,
    pub wav_short: PathBuf,
    pub wav_long: PathBuf,
}

pub fn require_fixtures() -> Option<FixturePaths> {
    let whisper_model = env_or_missing("WHISPER_TEST_MODEL")?;
    let vad_model = env_or_missing("WHISPER_TEST_VAD_MODEL")?;
    let wav_short = env_or_missing("WHISPER_TEST_WAV_SHORT")?;
    let wav_long = env_or_missing("WHISPER_TEST_WAV_LONG")?;
    Some(FixturePaths {
        whisper_model,
        vad_model,
        wav_short,
        wav_long,
    })
}

pub fn shared_engine(model: PathBuf) -> &'static WhisperEngine {
    static ENGINE: OnceLock<WhisperEngine> = OnceLock::new();
    ENGINE.get_or_init(|| {
        WhisperEngine::new(&model).expect("WhisperEngine::new com modelo de fixture")
    })
}

fn env_or_missing(var: &str) -> Option<PathBuf> {
    match std::env::var(var) {
        Ok(v) if !v.is_empty() => {
            let p = PathBuf::from(&v);
            if p.exists() {
                Some(p)
            } else {
                eprintln!("[SKIP] {} = '{}' aponta para caminho inexistente", var, v);
                None
            }
        }
        _ => {
            eprintln!("[SKIP] Env var {} nao definida", var);
            None
        }
    }
}

pub fn load_wav_f32_mono(path: &Path) -> Result<Vec<f32>, Box<dyn std::error::Error>> {
    let mut reader = hound::WavReader::open(path)?;
    let spec = reader.spec();
    assert_eq!(
        spec.channels, 1,
        "Fixture WAV deve ser mono, mas tem {} canais",
        spec.channels
    );
    assert_eq!(
        spec.sample_rate, 16_000,
        "Fixture WAV deve ser 16 kHz, mas e {} Hz",
        spec.sample_rate
    );
    let samples: Vec<f32> = match spec.sample_format {
        hound::SampleFormat::Float => reader.samples::<f32>().collect::<Result<Vec<_>, _>>()?,
        hound::SampleFormat::Int => {
            let max = (1u32 << (spec.bits_per_sample - 1)) as f32;
            reader
                .samples::<i16>()
                .map(|s| s.map(|v| v as f32 / max))
                .collect::<Result<Vec<_>, _>>()?
        }
    };
    Ok(samples)
}

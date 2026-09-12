mod common;

use std::path::PathBuf;
use std::time::Duration;

use whisper_speech_lib::whisper::{WhisperEngine, WhisperOpts};

fn resolve_model() -> Option<PathBuf> {
    let p = match std::env::var("WHISPER_TEST_MODEL") {
        Ok(v) if !v.is_empty() => PathBuf::from(v),
        _ => {
            eprintln!("[SKIP] WHISPER_TEST_MODEL nao definido");
            return None;
        }
    };
    if !p.exists() {
        eprintln!("[SKIP] Modelo nao encontrado em {}", p.display());
        return None;
    }
    Some(p)
}

fn is_meaningful(text: &str, min_chars: usize, min_words: usize) -> bool {
    let trimmed = text.trim();
    trimmed.len() >= min_chars && trimmed.split_whitespace().count() >= min_words
}

fn audio_duration_secs(samples: &[f32]) -> u64 {
    (samples.len() as u64) / 16_000
}

// ═══════════════════════════════════════════════════════════════════════
// Testes que precisam de modelo real + WAV  —  #[ignore] por padrao
// ═══════════════════════════════════════════════════════════════════════

#[test]
#[ignore = "Requer WHISPER_TEST_MODEL e WHISPER_TEST_WAV_SHORT"]
fn transcribe_short_audio_yields_nontrivial_text() {
    let fixtures = common::require_fixtures().unwrap();
    let eng = common::shared_engine(fixtures.whisper_model);
    let samples = common::load_wav_f32_mono(&fixtures.wav_short).unwrap();

    let result = eng.transcribe(&samples, WhisperOpts::default()).unwrap();

    assert!(
        is_meaningful(&result.text, 10, 2),
        "texto curto (<10 chars ou <2 palavras): '{}'",
        result.text
    );
}

#[test]
#[ignore = "Requer WHISPER_TEST_MODEL e WHISPER_TEST_WAV_LONG"]
fn transcribe_long_audio_yields_large_text() {
    let fixtures = common::require_fixtures().unwrap();
    let eng = common::shared_engine(fixtures.whisper_model);
    let samples = common::load_wav_f32_mono(&fixtures.wav_long).unwrap();
    let dur = audio_duration_secs(&samples);

    let result = eng.transcribe(&samples, WhisperOpts::default()).unwrap();

    let word_count = result.text.split_whitespace().count();

    assert!(
        word_count >= 20,
        "audio de {}s gerou apenas {} palavras: '{}'",
        dur,
        word_count,
        result.text
    );
    assert!(
        word_count as u64 <= dur * 4,
        "word_count excede {} (= {} x 4s) — possivel alucinacao: {} palavras",
        dur * 4,
        dur,
        word_count
    );
}

#[test]
#[ignore = "Requer WHISPER_TEST_MODEL, WHISPER_TEST_VAD_MODEL e WHISPER_TEST_WAV_LONG"]
fn transcribe_long_with_vad_yields_comparable_text() {
    let fixtures = common::require_fixtures().unwrap();
    let eng = common::shared_engine(fixtures.whisper_model);
    let samples = common::load_wav_f32_mono(&fixtures.wav_long).unwrap();

    let result_no_vad = eng
        .transcribe(
            &samples,
            WhisperOpts {
                vad: false,
                ..WhisperOpts::default()
            },
        )
        .unwrap();

    let result_vad = eng
        .transcribe(
            &samples,
            WhisperOpts {
                vad: true,
                ..WhisperOpts::default()
            },
        )
        .unwrap();

    let wc_no_vad = result_no_vad.text.split_whitespace().count();
    let wc_vad = result_vad.text.split_whitespace().count();

    assert!(
        wc_vad as f64 >= wc_no_vad as f64 * 0.5,
        "VAD perdeu mais de 50% das palavras: sem-VAD={} vs com-VAD={}",
        wc_no_vad,
        wc_vad
    );
}

#[test]
#[ignore = "Requer WHISPER_TEST_MODEL e WHISPER_TEST_WAV_LONG"]
fn transcribe_long_audio_elapsed_bounded() {
    let fixtures = common::require_fixtures().unwrap();
    let eng = common::shared_engine(fixtures.whisper_model);
    let samples = common::load_wav_f32_mono(&fixtures.wav_long).unwrap();
    let dur = audio_duration_secs(&samples);

    let result = eng.transcribe(&samples, WhisperOpts::default()).unwrap();

    let max_elapsed = Duration::from_secs(dur * 4);
    assert!(
        result.elapsed < max_elapsed,
        "inferencia demorou {:.1}s para audio de {}s (limite {:.1}s)",
        result.elapsed.as_secs_f64(),
        dur,
        max_elapsed.as_secs_f64()
    );
}

#[test]
#[ignore = "Requer WHISPER_TEST_MODEL e WHISPER_TEST_WAV_LONG"]
fn transcribe_long_exceeds_clipboard_threshold() {
    let fixtures = common::require_fixtures().unwrap();
    let eng = common::shared_engine(fixtures.whisper_model);
    let samples = common::load_wav_f32_mono(&fixtures.wav_long).unwrap();

    let result = eng.transcribe(&samples, WhisperOpts::default()).unwrap();

    assert!(
        result.text.len() > whisper_speech_lib::clipboard::DEFAULT_INJECTION_THRESHOLD,
        "texto transcrito ({}) nao excede threshold do clipboard ({}): '{}'",
        result.text.len(),
        whisper_speech_lib::clipboard::DEFAULT_INJECTION_THRESHOLD,
        result.text
    );
}

// ═══════════════════════════════════════════════════════════════════════
// Testes sem WAV  —  rodam sempre que WHISPER_TEST_MODEL existir
// ═══════════════════════════════════════════════════════════════════════

#[test]
fn transcribe_empty_samples_does_not_panic() {
    let model = match resolve_model() {
        Some(p) => p,
        None => return,
    };
    let eng = common::shared_engine(model);
    let result = eng.transcribe(&[], WhisperOpts::default());
    match result {
        Ok(r) => assert!(
            r.text.is_empty(),
            "input vazio produziu texto: '{}'",
            r.text
        ),
        Err(_) => { /* erro aceitavel */ }
    }
}

#[test]
fn transcribe_silence_yields_empty_or_near_empty() {
    let model = match resolve_model() {
        Some(p) => p,
        None => return,
    };
    let eng = common::shared_engine(model);
    let samples = vec![0.0f32; 16_000]; // 1s de silencio
    let result = eng.transcribe(&samples, WhisperOpts::default()).unwrap();
    assert!(
        result.text.trim().is_empty() || result.text.split_whitespace().count() <= 2,
        "silencio produziu texto: '{}'",
        result.text
    );
}

#[test]
fn new_invalid_path_returns_error() {
    let result = WhisperEngine::new("__nonexistent_model_12345.bin");
    assert!(result.is_err());
}

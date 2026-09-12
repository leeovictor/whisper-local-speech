use std::path::PathBuf;
use std::time::Duration;

const DEFAULT_MODEL: &str = "ggml-base.bin";

fn resolve_model_path() -> PathBuf {
    if let Some(p) = std::env::args().nth(1) {
        return PathBuf::from(p);
    }
    if let Ok(p) = std::env::var("WHISPER_MODEL_PATH") {
        return PathBuf::from(p);
    }
    // Fallback: %LOCALAPPDATA%\WhisperSpeech\models\ggml-base.bin
    let data_dir = dirs::data_local_dir().unwrap_or_else(|| PathBuf::from("."));
    data_dir
        .join("WhisperSpeech")
        .join("models")
        .join(DEFAULT_MODEL)
}

fn maybe_download_instructions(path: &std::path::Path) {
    if !path.exists() {
        eprintln!("[!] Modelo não encontrado em: {}", path.display());
        eprintln!("    Faça o download manual:");
        eprintln!("    mkdir \"$env:LOCALAPPDATA\\WhisperSpeech\\models\" -Force");
        eprintln!(
            "    Invoke-WebRequest \"https://huggingface.co/ggerganov/whisper.cpp/resolve/main/{}\" -OutFile \"{}\"",
            DEFAULT_MODEL,
            path.display()
        );
        std::process::exit(1);
    }
}

fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt::init();
    whisper_rs::install_logging_hooks();

    let model_path = resolve_model_path();
    maybe_download_instructions(&model_path);

    let language = std::env::var("WHISPER_LANG").unwrap_or_else(|_| "pt".into());
    let vad = std::env::var("WHISPER_VAD")
        .map(|v| v == "1" || v == "true" || v == "yes")
        .unwrap_or(false);
    let duration = Duration::from_secs(
        std::env::var("WHISPER_DURATION")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(15),
    );
    let duration_display = duration.as_secs();

    println!(
        "Gravando {}s (lang={}, vad={})...",
        duration_display, language, vad
    );
    let audio = whisper_speech_lib::audio::record_for(duration)?;
    println!(
        "Capturados {} samples @ {} Hz mono f32",
        audio.samples.len(),
        audio.sample_rate
    );

    println!("Carregando modelo: {}", model_path.display());
    let engine = whisper_speech_lib::whisper::WhisperEngine::new(&model_path)?;

    println!("Transcrevendo...");
    let result = engine.transcribe(
        &audio.samples,
        whisper_speech_lib::whisper::WhisperOpts {
            language,
            translate: false,
            vad,
            initial_prompt: whisper_speech_lib::whisper::initial_prompt_from_env(),
        },
    )?;

    println!("---\n{}\n---", result.text);
    println!("Tempo (inferência): {:.2}s", result.elapsed.as_secs_f64());

    Ok(())
}

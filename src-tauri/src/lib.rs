pub mod app_state;
pub mod audio;
pub mod clipboard;
pub mod hotkey;
pub mod injection;
pub mod tray;
pub mod whisper;
pub mod window_target;

use std::sync::atomic::AtomicBool;

use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tracing_subscriber::fmt::init();
    tauri::Builder::default()
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, shortcut, event| {
                    if event.state == tauri_plugin_global_shortcut::ShortcutState::Pressed {
                        if shortcut == &hotkey::cancel_shortcut() {
                            hotkey::on_cancel_pressed(app);
                        } else {
                            hotkey::on_hotkey_pressed(app);
                        }
                    }
                })
                .build(),
        )
        .plugin(tauri_plugin_notification::init())
        .setup(|app| {
            let model_path = app_state::default_model_path();
            if !model_path.exists() {
                eprintln!(
                    "[!] Modelo não encontrado em: {}",
                    model_path.display()
                );
                eprintln!("    Faça o download manual:");
                eprintln!("    mkdir \"$env:LOCALAPPDATA\\WhisperSpeech\\models\" -Force");
                eprintln!("    Invoke-WebRequest https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-small.bin -OutFile \"{}\"", model_path.display());
                std::process::exit(1);
            }

            let engine = crate::whisper::WhisperEngine::new(&model_path)
                .expect("falha ao carregar o modelo Whisper");

            app.manage(app_state::AppState {
                fsm: std::sync::Arc::new(std::sync::Mutex::new(
                    app_state::FsmState::Idle,
                )),
                whisper: std::sync::Arc::new(engine),
                recording: std::sync::Arc::new(std::sync::Mutex::new(None)),
                target: std::sync::Arc::new(std::sync::Mutex::new(None)),
                paused: AtomicBool::new(false),
            });

            tray::build(app.handle())?;

            match hotkey::install_hotkey(app.handle()) {
                Ok(_) => {}
                Err(e) => {
                    eprintln!("[!] {}", e);
                    eprintln!("    Outro aplicativo pode estar usando Ctrl+Alt+Space.");
                    eprintln!("    Feche o outro app ou mude a hotkey.");
                    std::process::exit(1);
                }
            }

            hotkey::spawn_watchdog(app.handle().clone());

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
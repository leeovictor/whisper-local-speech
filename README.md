# WhisperSpeech

Aplicativo Windows de speech-to-text residente no tray: um hotkey global grava o microfone, transcreve localmente com Whisper (whisper.cpp) e digita o resultado na janela focada.

> **Status: em desenvolvimento.** A especificação autoritativa está em [`docs/PLAN.md`](docs/PLAN.md) e o fluxo de trabalho em [`AGENTS.md`](AGENTS.md).

## Estrutura

- `src-tauri/` — backend Rust (Tauri v2)
- `ui/` — frontend da janela de settings (React + Vite + TS)
- `docs/PLAN.md` — plano técnico, arquitetura e roadmap

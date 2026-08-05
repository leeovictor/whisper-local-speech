# WhisperSpeech

Aplicativo Windows de speech-to-text residente no tray: um hotkey global grava o microfone, transcreve localmente com Whisper (whisper.cpp) e digita o resultado na janela focada.

> **Status: em desenvolvimento.** A especificação autoritativa está em [`docs/PLAN.md`](docs/PLAN.md) e o fluxo de trabalho em [`AGENTS.md`](AGENTS.md).

## Estrutura

- `src-tauri/` — backend Rust (Tauri v2)
- `ui/` — frontend da janela de settings (React + Vite + TS)
- `docs/PLAN.md` — plano técnico, arquitetura e roadmap

## Repositório do whisper.cpp

O backend de transcrição usa o [whisper.cpp](https://github.com/ggml-org/whisper.cpp) (antigo `ggerganov/whisper.cpp`, migrado para `ggml-org`), via binding `whisper-rs` 0.16 (whisper.cpp v1.9.x), compilado com o backend GPU Vulkan. Pontos-chave:

- **GPU cross-vendor**: o backend Vulkan do ggml cobre AMD, Intel e NVIDIA com fallback automático para CPU; feature `cuda` existe como opt-in apenas para build exclusivo NVIDIA.
- **Modelos**: baixados manualmente do Hugging Face — Whisper em `huggingface.co/ggerganov/whisper.cpp` e VAD (Silero) em `huggingface.co/ggml-org/whisper-vad` — salvos em `%LOCALAPPDATA%\WhisperSpeech\models\` (ver `models.txt`).
- **Build**: o `whisper-rs-sys` compila o whisper.cpp via CMake/MSBuild com `GGML_VULKAN=ON`, exigindo `VULKAN_SDK` (ver `RESOURCES.md`).
- **Discussões**: dúvidas sobre backends GPU, benchmarks e build do ggml em [ggml-org/whisper.cpp Discussions](https://github.com/ggml-org/whisper.cpp/discussions).

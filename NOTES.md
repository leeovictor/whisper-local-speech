# Notes

## Preferências do usuário

- Idioma: português para explicações; termos técnicos em inglês quando não têm tradução canônica (Vulkan, backend, shader, loader, ICD).
- Dev Rust/back-end; já viu OpenGL/CUDA por cima — não precisa revisitar conceitos básicos de CPU/memória.
- Prefere lições ancoradas no projeto real (WhisperSpeech) — o interesse nasceu do build (`VULKAN_SDK`, `GGML_VULKAN=ON`).
- Sessões curtas; uma lição por sessão.

## Contexto relevante do projeto

- App: WhisperSpeech, Tauri v2 + Rust. Backend de transcrição: whisper-rs 0.16 → whisper.cpp com ggml.
- Feature default do whisper-rs: `vulkan` (AGENTS.md: "covers AMD/Intel/NVIDIA, automatic CPU fallback"). Feature `cuda` existe como opt-in.
- Build do whisper-rs-sys (Windows): CMake build do whisper.cpp com `GGML_VULKAN=ON`, exige `VULKAN_SDK` (panic no build.rs:226), linka `vulkan-1`.
- SDK instalado: `C:\VulkanSDK\1.4.350.0` (env vars de máquina `VULKAN_SDK`).
- Erro visto pelo usuário quando faltava env: "Please install Vulkan SDK and ensure that VULKAN_SDK env variable is set".

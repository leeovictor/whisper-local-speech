# Conhecimento prévio declarado + missão estabelecida

O usuário declarou que é dev Rust/back-end com exposição superficial a gráficos (já viu OpenGL e CUDA "por cima", sem profundidade), e definiu como missão entender o Vulkan primeiro pelo build do WhisperSpeech (por que o `whisper-rs` exige `VULKAN_SDK` e o que os artefatos do build fazem) e depois como porta de entrada para GPU/gráficos em geral. Sessões curtas, ancoradas no projeto real, em português.

## Implicações

- Não revisitar fundamentos de CPU/memória; partir do mental model CPU (latency) vs GPU (throughput) direto.
- A ZPD atual: ecossistema e build (loader/ICD/SDK/SPIR-V, backends do ggml) — NÃO API-level programming nem shader authoring ainda.
- Próximas lições naturais, em ordem de dependência: (2) SPIR-V/glslc e o caminho do shader, (3) loader vs ICD em detalhe e diagnóstico com validation layers/vulkaninfo, (4) backends do ggml e como o backend é escolhido em runtime, (5) comparação CUDA vs Vulkan no whisper.cpp.
- Evidência inicial do exercício (rastro de shaders no build) valida o entendimento da lição 1 quando o usuário confirmar.

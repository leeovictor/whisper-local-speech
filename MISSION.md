# Missão: Entender Vulkan

## Por quê

O usuário desenvolve o **WhisperSpeech** (app Windows de speech-to-text em Rust/Tauri) cujo backend de transcrição é o whisper.cpp/whisper-rs compilado com o backend GPU **Vulkan**. Ele precisa dominar o que Vulkan é — e o que acontece em cada fase (build, link, runtime) — para não tropeçar nos problemas de build que já enfrentou (`VULKAN_SDK`, CMake/MSBuild, shaders) e para conseguir diagnosticar desempenho da transcrição. Em paralelo, quer usar isso como porta de entrada para gráficos/GPU em geral.

## Sucesso parece com

- Explicar, sem consultar nada, por que o `whisper-rs` exige `VULKAN_SDK` no build mas não no runtime, e o que cada um dos artefatos do build faz (glslc → SPIR-V, vulkan-1.lib, loader vs ICD).
- Navegar o build do `whisper-rs-sys` (CMake flags `GGML_*`, backend selecionado) e escolher backend/feature com consciência das trocas (CPU vs Vulkan vs CUDA) para o app dele.
- Ler um log de build/erro de Vulkan e saber dizer em qual camada ele ocorreu (shader, loader, driver, API).
- Rodar os tools do SDK (`vulkaninfo`, validation layers) para inspecionar o hardware.
- Ter o vocabulário para seguir o vulkan-tutorial.com até a primeira renderização, se quiser aprofundar em gráficos.

## Restrições

- Sessões curtas; conhecimento aplicável imediatamente ao projeto real.
- Usuário é dev Rust/back-end com exposição superficial a gráficos (OpenGL/CUDA já vistos por cima) — pular revisão de conceitos de CPU/memória.
- Material em português (definições e lições), termos técnicos mantidos em inglês quando não têm tradução canônica.

## Fora de escopo

- Programar em Vulkan (API-level) por enquanto — objetivo é entender o ecossistema e o build, não escrever renderer.
- Shader authoring (GLSL/HLSL) em profundidade.
- CUDA/ROCm em detalhe (só o suficiente para comparar com Vulkan no contexto do ggml).

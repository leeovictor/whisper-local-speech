# Recursos — Vulkan

## Knowledge

- [Vulkan Tutorial — Introduction (vulkan-tutorial.com)](https://vulkan-tutorial.com/Introduction)
  O ponto de entrada canônico para entender a filosofia do Vulkan (explicit API, baixo overhead) antes de qualquer código. Use para: visão geral conceitual, mental model da API, e mais tarde como trilha prática.
- [Vulkan® 1.4 Specification (docs.vulkan.org)](https://docs.vulkan.org/spec/latest/index.html)
  A fonte primária definitiva da API. Use para: consultar o que cada termo significa com precisão (loader, instance, physical device, pipeline).
- [Vulkan — Site oficial (vulkan.org)](https://www.vulkan.org/)
  Página da Khronos: notícias, especificação, SDK, drivers e a lista oficial de comunidades. Use para: verificar estado atual da API (ex.: Vulkan 1.4, SDK LunarG 1.4.357).
- [Vulkan SDK (LunarG)](https://vulkan.lunarg.com/)
  O SDK instalado no projeto (`C:\VulkanSDK\1.4.350.0`). Documentação oficial do SDK: validation layers, glslc, vulkaninfo. Use para: entender o que cada ferramenta do SDK faz.
- [whisper.cpp README — seção "Vulkan GPU support"](https://github.com/ggml-org/whisper.cpp)
  "Cross-vendor solution which allows you to accelerate workload on your GPU." Use para: contexto de por que o ggml tem backend Vulkan e como habilitar.
- [whisper-rs-sys build.rs (no registry local)](C:\Users\leona\.cargo\registry\src\index.crates.io-1949cf8c6b5b557f\whisper-rs-sys-0.15.0\build.rs)
  Fonte primária do que acontece no build do projeto: `GGML_VULKAN=ON`, `rustc-link-lib=vulkan-1`, exigência de `VULKAN_SDK` (panic na linha 226). Use para: responder qualquer pergunta sobre o build do WhisperSpeech.
- [A trip through the Graphics Pipeline (Aras Pranckevičius)](https://fgiesen.wordpress.com/2011/07/09/a-trip-through-the-graphics-pipeline-2011-index/)
  Explicação detalhada do pipeline gráfico. Use para: quando quiser aprofundar o que acontece dentro da GPU.
- [How GPU Acceleration Works (Khronos/community)](https://www.khronos.org/developers/)
  Portal de aprendizado da Khronos com vídeos e palestras. Use para: vídeos introdutórios de GPU/API.

## Wisdom (Comunidades)

- [r/vulkan (Reddit)](https://www.reddit.com/r/vulkan)
  Comunidade ativa de programadores Vulkan. Use para: tirar dúvidas de conceito/API, ver problemas reais que outros enfrentam.
- [Vulkan Discord oficial](https://discord.gg/vulkan)
  Canal oficial da Khronos. Use para: perguntas rápidas e discussão de roadmap.
- [Vulkan Forum (community.khronos.org)](https://community.khronos.org/)
  Fórum oficial da Khronos. Use para: perguntas sobre a especificação em si.
- [ggml-org/whisper.cpp Discussions](https://github.com/ggml-org/whisper.cpp/discussions)
  Use para: dúvidas sobre backends GPU no whisper.cpp, benchmarks, e problemas de build do ggml.

## Gaps

- Não encontrei ainda uma fonte única, curta e de alta confiança explicando o modelo **loader → ICD → driver** (por que o runtime não precisa do SDK). Até encontrar, a lição usa a spec da Khronos + o build.rs local como fontes.
- Benchmarks GPU vs CPU do whisper.cpp para GPUs de desktop médias — a issue de benchmark existe ([#89](https://github.com/ggml-org/whisper.cpp/issues/89)) mas os dados são crowdsourced e antigos.

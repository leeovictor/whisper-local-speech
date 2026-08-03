# CI smoke build do installer Windows

O smoke build do Windows usa `windows-2022` pinado e uma matriz `vulkan`/`cpu-only`. A variante Vulkan instala o LunarG Vulkan SDK por download direto de uma versão fixa e o reutiliza via cache, porque o runner não fornece o SDK; a variante CPU-only valida rapidamente o empacotamento sem exercitar o sub-build Vulkan. O workflow usa um diretório Cargo curto para evitar o limite de caminho do FileTracker do MSBuild, gera apenas NSIS e envia artifacts temporários, sem modelo bundleado, assinatura, testes ou publicação de release.

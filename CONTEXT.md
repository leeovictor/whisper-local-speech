# WhisperSpeech

Vocabulário compartilhado para o desenvolvimento e a distribuição do WhisperSpeech.

## Language

**Installer**:
Pacote instalável do WhisperSpeech para Windows, produzido para verificar ou entregar a aplicação.
_Avoid_: setup, pacote de instalação

**Installer de smoke**:
Installer criado para provar que o empacotamento continua funcionando; não é uma entrega de distribuição.
_Avoid_: release, installer final

**Installer de release**:
Installer destinado a usuários finais, com os requisitos de distribuição definidos para o produto, como modelo, assinatura e atualização.
_Avoid_: smoke build, artifact

**Smoke build**:
Build automatizado cujo objetivo é detectar regressões no empacotamento, sem publicar uma release.
_Avoid_: release pipeline

**Variante de build**:
Configuração do backend usada por um smoke build: `vulkan`, com aceleração disponível, ou `cpu-only`, sem a feature Vulkan.
_Avoid_: flavor, tipo de job

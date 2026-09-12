# AGENTS.md

## Status

Project is **in-progress** (Fase 1 concluída: US-1 — CLI PoC). `docs/PLAN.md` is the authoritative spec (stack, architecture, module layout, roadmap phases) — read it before writing any code. O board do Trello ([WhisperSpeech](https://trello.com/b/Bq99jJqO)) reflete o estado real de cada user story; consulte-o antes de iniciar qualquer tarefa para saber o que está em Backlog, Ready, In Progress, ou Done.

## Quadro Trello

O board do Trello em `https://trello.com/b/Bq99jJqO/whisperspeech` é a fonte oficial de priorização do projeto. Colunas:

- **Backlog** — user stories a implementar, ordenadas por prioridade (posição no topo = mais prioritária).
- **Ready** — próxima US a pegar, já refinada.
- **In Progress** — US sendo trabalhada no momento (mover para esta coluna ao iniciar).
- **Validar no Windows** — código escrito, aguardando build+teste no Windows nativo.
- **Done** — US completa, validada no Windows e mergeada na `main`.

### Regras para o agente

1. **Consultar o board antes de começar qualquer tarefa** para confirmar qual US está em Ready ou é a próxima no Backlog.
2. **Mover a US para In Progress** ao iniciar a implementação (antes de codar).
3. **Submeter stack de PRs** via `gh stack` (ver skill `.agents/skills/gh-stack/`) após cada camada.
4. **Após validação no Windows e merge**, mover a US para Done e puxar a próxima do Backlog → Ready (ou In Progress se não houver impedimento).

## Fluxo de desenvolvimento (WSL2 → Windows)

**Implementação acontece no WSL2; build e teste rodam no Windows nativo (PowerShell, ambiente já configurado).** Detalhes e justificativa em `docs/PLAN.md` §1.4 "WSL2 vs Windows nativo".

Regras para o agente durante implementação no WSL2:
- **NÃO rodar** `cargo build`, `cargo check`, `cargo run`, `cargo test`, `cargo tauri dev`, `cargo tauri build`, `cargo clippy`, build de installer (MSI/NSIS), nem compilar `whisper-rs` (Vulkan/CUDA). Esses comandos falham ou produzem binário Linux que não exercita nenhuma API Windows (WASAPI/WebView2/SendInput/tray/Win32 clipboard).
- **NÃO tentar** cross-compile Linux→Windows ad-hoc; o ambiente Windows nativo já está pronto e é o caminho oficial.
- **Pode** editar código, rodar `git`, Vite/`npm run dev` (frontend apenas, se aplicável), `cargo fmt`, `cargo doc`, verificação de sintaxe via LSP/tower-lsp.
- **Deferir build/teste** ao passo Windows: quando uma tarefa exigir validação de compilação ou runtime, indique claramente no plano a ação a ser executada no PowerShell do Windows (ex.: `cargo tauri dev` para testar mic/tray/hotkey/SendInput/WebView2). Não simule o resultado nem marque a tarefa como concluída sem essa validação.
- Manter o projeto no filesystem do Windows (`/mnt/c/...`), nunca dentro do filesystem do WSL2.

## Build e teste no Windows nativo (PowerShell)

Pré-requisito obrigatório — **curto-circuito do MAX_PATH (MSBuild FileTracker)**:
- O build do `whisper-rs-sys` (vulkan) gera um sub-build CMake aninhado (`vulkan-shaders-gen`, ExternalProject do ggml) cujos caminhos de tracking ultrapassam 260 chars partindo de `C:\Users\leona\Projects\whisper-speech\src-tauri\target\...`. O MSBuild FileTracker falha com `FileTracker: error FTK1011: could not create the new file tracking log file` (e o CMake reporta de forma enganosa `No CMAKE_C_COMPILER could be found`). `LongPathsEnabled=1` no registro **não** resolve — FileTracker do MSBuild ignora long paths.
- **Fix**: definir `CARGO_TARGET_DIR` para um caminho curto (ex.: `C:\Users\leona\wt`) em todo comando de build/run. Sem isso, `npm run tauri dev` e `cargo build` sempre falham no passo do whisper-rs.

Comandos (rodar na raiz do repositório, **não** em `ui/` — de `ui/` o CLI falha com "Couldn't recognize the current folder as a Tauri project"):
```powershell
$env:CARGO_TARGET_DIR = "C:\Users\leona\wt"
npm run tauri dev          # build Rust + vite dev + abre o app (vite em http://localhost:1420)
```
- Primeiro build demora ~4-5 min (compila whisper.cpp com Vulkan via MSBuild); rebuilds incrementais ~10-20 s.
- Para validar só o backend sem abrir o app: `cargo build` em `src-tauri/` com o mesmo `CARGO_TARGET_DIR`.
- Validar manualmente no app: mic (WASAPI), hotkey, tray, injeção de texto (SendInput/clipboard), WebView2.

## Testes unitários e de integração (Windows nativo)

```powershell
$env:CARGO_TARGET_DIR = "C:\Users\leona\wt"

# Testes puros (Camada A — sem modelo)
cargo test --lib whisper::tests
# OU direto no diretório src-tauri:
Set-Location src-tauri; cargo test --lib whisper::tests

# Testes com modelo real (Camada B — requer fixtures)
# whisper.cpp nao tolera multiplos WhisperContext no mesmo processo → shared_engine (OnceLock)
cargo test --test whisper_integration -- --ignored --nocapture
```

### Fixtures para Camada B (whisper_integration)

Definir env vars antes de rodar os testes de integração:

```powershell
$env:WHISPER_TEST_MODEL    = "$env:LOCALAPPDATA\WhisperSpeech\models\ggml-tiny.bin"
$env:WHISPER_TEST_VAD_MODEL = "$env:LOCALAPPDATA\WhisperSpeech\models\ggml-silero-vad.bin"
$env:WHISPER_TEST_WAV_SHORT = "C:\Users\leona\wt\fixtures\pt_short.wav"
$env:WHISPER_TEST_WAV_LONG  = "C:\Users\leona\wt\fixtures\pt_long.wav"
```

Download do modelo tiny (se ainda não baixado):
```powershell
mkdir "$env:LOCALAPPDATA\WhisperSpeech\models" -Force
Invoke-WebRequest "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-tiny.bin" -OutFile "$env:LOCALAPPDATA\WhisperSpeech\models\ggml-tiny.bin"
Invoke-WebRequest "https://huggingface.co/ggml-org/whisper-vad/resolve/main/ggml-silero-v6.2.0.bin" -OutFile "$env:LOCALAPPDATA\WhisperSpeech\models\ggml-silero-vad.bin"
```

WAVs de fixture (16kHz mono f32) — gravar manualmente ou baixar de domínio público (ex: Common Voice pt).
NÃO commitar WAVs no repo (são binários grandes).

Geração via TTS nativo do Windows (SAPI):
```powershell
New-Item -ItemType Directory -Path "C:\Users\leona\wt\fixtures" -Force
Add-Type -AssemblyName System.Speech
$format = New-Object System.Speech.AudioFormat.SpeechAudioFormatInfo(16000, [System.Speech.AudioFormat.AudioBitsPerSample]::Sixteen, [System.Speech.AudioFormat.AudioChannel]::Mono)

$synth = New-Object System.Speech.Synthesis.SpeechSynthesizer
$synth.SelectVoice("Microsoft Maria Desktop")
$synth.SetOutputToWaveFile("C:\Users\leona\wt\fixtures\pt_short.wav", $format)
$synth.Speak("Ola, bom dia. Este e um teste curto de transcricao de voz.")
$synth.Dispose()

$longText = "Este e um teste de transcricao longa para o modulo Whisper. O objetivo deste teste e verificar se o sistema consegue transcrever corretamente um audio de maior duracao, com varias frases encadeadas. A qualidade da transcricao depende do modelo utilizado e das condicoes do audio. Em ambientes controlados, o Whisper apresenta excelente desempenho para reconhecimento de fala em portugues brasileiro. Estamos validando agora se o texto transcrito tem tamanho suficiente para ultrapassar o limite de duzentos caracteres, o que acionaria o caminho de injecao via clipboard em vez de digitacao caractere por caractere. Esta e uma funcionalidade importante para garantir que textos muito longos nao travem o sistema durante a injecao."

$synth2 = New-Object System.Speech.Synthesis.SpeechSynthesizer
$synth2.SelectVoice("Microsoft Maria Desktop")
$synth2.SetOutputToWaveFile("C:\Users\leona\wt\fixtures\pt_long.wav", $format)
$synth2.Speak($longText)
$synth2.Dispose()
```

## Critical constraints

- **Windows-only app** (WASAPI, WebView2, `SendInput`, Win32 tray/hotkey/clipboard). Build and run on **Windows native**. WSL2 can edit code and run Vite/git but cannot run `cargo tauri dev`, test runtime behavior, build MSI (WiX), or build `whisper-rs` with Vulkan/CUDA. If working from WSL2, keep the repo on the Windows filesystem (`/mnt/c/...`), never inside the WSL2 filesystem. See `docs/PLAN.md` §1.4 "WSL2 vs Windows nativo".
- **Default `whisper-rs` feature is `vulkan`** (covers AMD/Intel/NVIDIA, automatic CPU fallback). A `cuda` feature exists as opt-in for a separate NVIDIA-only build only — do not enable by default.
- **Product name**: `WhisperSpeech`, identifier `com.whisperspeech.app`. Default language: Portuguese (`pt`). Default model: `large-v3`.
- `whisper-rs` upstream moved from GitHub to Codeberg (GitHub repo archived). Pin via crates.io, not a git rev to the archived repo.

## Stack (decided, not negotiable)

Tauri v2 + Rust backend / React+Vite+TS settings UI. Whisper in-process via `whisper-rs` 0.16 (whisper.cpp). Text injection: `enigo` SendInput for short, `arboard` + `clipboard-win` backup/restore for >~200 chars. Audio: `cpal` (WASAPI, 16k mono f32), `rubato` resample fallback. See `docs/PLAN.md` §4 for the exact `Cargo.toml` dependency set and §5 for the directory layout — follow both.

## Repo configuration

- `.agents/skills/gh-stack/` — stacked-PR workflow skill; use when creating chains of dependent PRs.
- Git remote: `git@github.com:leeovictor/whisper-local-speech.git` (note: repo name differs from local directory name).

## CI de empacotamento

- `.github/workflows/build-windows-smoke.yml` valida o empacotamento NSIS em `windows-2022` para as variantes `vulkan` e `cpu-only`.
- O smoke build não publica releases, não inclui modelo, não assina artefatos e não executa testes; ele apenas envia os installers como artifacts temporários.
- O installer de distribuição, com modelo bundleado, assinatura e auto-update, continua sendo a entrega da Fase 6.

## Conventions

- Plan, README, and user-facing strings are in **Portuguese**; keep new docs/UI strings consistent with that unless told otherwise.
- Source the planned module names from `docs/PLAN.md` §5/§6 (`audio.rs`, `whisper.rs`, `injection.rs`, `hotkey.rs`, `tray.rs`, `model_download.rs`, `config.rs`, `window_target.rs`, `app_state.rs`) when scaffolding.

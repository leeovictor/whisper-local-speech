# Whisper Speech — Aplicativo Windows de Speech-to-Text

## 1. Resumo executivo

Aplicativo **residente no tray** para Windows 10/11 que, ao acionar um hotkey global, grava áudio do microfone, transcreve localmente com Whisper e digita o resultado na janela focada do usuário (browser, terminal, editor, chat, etc.).

### Decisões técnicas (após análise de viabilidade)

| Dimensão | Decisão | Justificativa resumida |
|---|---|---|
| **Stack** | **Tauri v2** (Rust + WebView2 opcional) | Binary único (~3–10 MB sem modelo), tray maduro, hotkey oficial, installer MSI/NSIS pequeno, auto-update. Python/Electron seriam mais pesados para um utilitário residente. |
| **Backend Whisper** | **whisper.cpp via `whisper-rs` 0.16** (in-process) | Latência mais baixa (sem startup Python/PyTorch), ~1 GB RAM no small, Vulkan → GPU AMD/Intel/NVIDIA, Silero VAD nativo, binary único. |
| **Inserção de texto** | **`SendInput` + `KEYEVENTF_UNICODE`** via `enigo.text()` como padrão; **clipboard paste** (com backup/restore) para textos > ~200 chars | SendInput funciona em browsers, terminais, editores, Office, Electron, com Unicode/emoji. Clipboard é O(1) para texto longo mas clobbers clipboard do usuário. |
| **Modelo padrão** | **`large-v3`** (2.9 GiB disco, ~3.9 GB RAM) | Melhor qualidade em pt, code-switching (inglês no meio) e jargão/siglas; cabe na GPU Vulkan (GTX 1070, 8 GB) e nos 16 GB de RAM da máquina-alvo. `small`/`base` seguem como opções leves via `WHISPER_MODEL_PATH`. |
| **Idioma** | Português (`pt`) como default; configurável | whisper.cpp aceita `language="pt"`. |
| **Hotkey** | `Ctrl+Alt+Space` (toggle); configurável em settings | Combinação com baixo conflito no Windows. |
| **UI** | Tray icon + pequena janela de settings (WebView2) | Tauri `tray-icon` core API + janela opcional. |

### Decisões confirmadas (após feedback)

1. **Framework do frontend**: **React + Vite + TypeScript** (`@tauri-apps/api` para IPC). Componentes planejados: `HotkeyPicker`, `ModelPicker`, `LanguagePicker`, `InjectionSettings`, `GeneralSettings`.
2. **Distribuição do modelo**: default `ggml-large-v3.bin` (~2,9 GiB). Bundle no installer vs. download on-demand na 1ª execução é **decisão pendente da Fase 6**; até lá o modelo é providenciado manualmente em `%LOCALAPPDATA%\WhisperSpeech\models\` (ou via `WHISPER_MODEL_PATH`).
3. **GPU build**: **feature `vulkan` ativa por default** — cobre AMD/Intel/NVIDIA sem CUDA toolkit em build time; fallback automático para CPU se GPU não detectada. Build único cobre CPU + qualquer GPU. Feature `cuda` mantida como opt-in para um build alternativo NVIDIA-only (futuro, só se benchmarks justificarem).
4. **Backend Whisper**: **somente `whisper-rs`** (whisper.cpp). Sem sidecar faster-whisper, sem abstração pluggable — manter simples.
5. **Nome do produto**: `WhisperSpeech` (identifier `com.whisperspeech.app`), repo/diretório `whisper-speech`.

### Ambiente de desenvolvimento — WSL2 vs Windows nativo

⚠️ **Recomendação forte: desenvolver no Windows nativo, não no WSL2.**

O projeto é 100% Windows-only por design: WASAPI (`cpal`), WebView2 (Tauri no Windows), `SendInput` (`enigo`), Win32 clipboard (`arboard`/`clipboard-win`), `Shell_NotifyIcon` tray, hotkeys Win32. Cada uma dessas APIs tem implementação **diferente** no Linux (ALSA, WebKitGTK, X11/Wayland/libei, x11rb/wl-clipboard, StatusNotifierItem, X11 hotkeys). Um binário Linux construído no WSL2 exercitaria **nenhum** dos code paths que serão entregues.

**O que o WSL2 NÃO consegue fazer para este projeto:**
- `cargo tauri dev` com hot-reload — não há path documentado/Oficial; tentar cross-compile + WSL interop launch é frágil e não testado. Issues WSL2 no Tauri são fechadas como "upstream / not planned" ([#8504](https://github.com/tauri-apps/tauri/issues/8504)).
- Testar runtime behavior Windows: mic (WASAPI), hotkeys Win32, tray (`Shell_NotifyIcon`), `SendInput`, Win32 clipboard, WebView2 — todos exigem o `.exe` rodando no Windows host.
- Build `.msi` (WiX é Windows-only).
- Build `whisper-rs` com Vulkan/CUDA (precisa Windows Vulkan/CUDA SDK; cross-compile Linux→Windows não documentado, CMake-based, precisa `ninja` + `LIBCLANG_PATH` + talvez `WHISPER_DONT_GENERATE_BINDINGS=1`).
- Debug Rust com breakpoints (painful cross-boundary).

**O que o WSL2 consegue fazer** (secundário, útil mas não essencial):
- Editar código, git, shell tools (se preferir tooling Linux).
- Frontend Vite dev server (HMR over network para o `.exe` rodando no Windows).
- CI / release builds do `.exe` + installer **NSIS** via `cargo tauri build --runner cargo-xwin --target x86_64-pc-windows-msvc` ([caminho oficial](https://v2.tauri.app/distribute/windows-installer/), descrito como "last resort", NSIS-only).
- Cross-compile `.exe` ad-hoc para teste no Windows host.

**Workflows viáveis (em ordem de preferência):**

1. **(RECOMENDADO) Windows nativo**: instalar MSVC Build Tools + WebView2 runtime + Rust (`stable-msvc`) + Node.js + `cargo install tauri-cli`. Terá `cargo tauri dev` com hot-reload completo, MSI/NSIS bundling, teste nativo de mic/tray/hotkey/SendInput/clipboard/WebView2, debug com breakpoints. WSL2 opcional só para editor/shell/git, acessando arquivos do Windows via `/mnt/c/...` — **não** colocar o projeto no filesystem do WSL2 (quebra WiX e outros tools Windows, [Tauri #8504](https://github.com/tauri-apps/tauri/issues/8504)).

2. **(Aceitável com fricção) Editar no WSL2 + build/run no Windows**: projeto no filesystem do Windows (ex: `C:\Users\...\Projects\whisper-speech`), acessível do WSL2 via `/mnt/c/Users/.../Projects/whisper-speech`. Edita código do WSL2, roda `cargo tauri dev` e testa no Windows. Friction: dependência de path `/mnt/c/`, I/O mais lento, mas funcional.

3. **(NÃO recomendado) Projeto no filesystem do WSL2 + cross-compile**: quebra no WiX/MSI, sem hot-reload do Rust, sem teste de runtime no WSL2, com fricção no `whisper-rs` (CMake não documentado para cross-compile Linux→Windows).

**Conclusão**: Windows nativo como ambiente primário. Para conforto do tooling Linux, manter o projeto no filesystem do Windows e acessar via `/mnt/c/...` do WSL2.

---

## 2. Análise de viabilidade (resumo executivo das 3 pesquisas técnicas)

### 2.1 Tauri v2 vs Python (PyInstaller) vs Electron

| Dimensão | Tauri v2 (Rust + whisper-rs) | Python (PyInstaller) | Electron |
|---|---|---|---|
| Binary size (sem modelo) | ~3–10 MB | ~30–80 MB | ~150–200 MB |
| Runtime dependency | WebView2 (já vem no Win10/11) | None (frozen) | Bundles Chromium |
| RAM idle | baixa (process Rust pequeno + webview) | média | alta (multi-process Chromium) |
| Whisper engine | whisper.cpp via whisper-rs (in-process) | **faster-whisper/CTranslate2** (melhor Python) | wraps qualquer um, sem vantagem nativa |
| Hotkey | `tauri-plugin-global-shortcut` (oficial) | `keyboard`/`pynput` | `globalShortcut` (built-in) |
| Áudio | `cpal` (WASAPI) + `hound` | `sounddevice` + `soundfile` | `getUserMedia` (limitado) ou addon nativo |
| Injeção de texto | `enigo` + `arboard` (+ `windows` SendInput) | `pywin32`/`ctypes` + `pyperclip` | `nut-js`/`robotjs` |
| Tray | Tauri core `tray-icon` (maduro) | `pystray` | `Tray` (built-in) |
| Auto-update | `tauri-plugin-updater` | DIY | `electron-updater` |
| Packaging | MSI/NSIS, cross-compilável | Inno Setup/NSIS via PyInstaller | electron-builder |
| Complexidade dev | 2 linguagens (Rust + JS mínimo) | 1 linguagem, protótipo rápido | 1 linguagem, mas pesado |

**Veredito**: Tauri v2 é o melhor encaixe porque (a) o app é residente/tray, (b) precisa de injeção de keystrokes em janelas arbitrárias (Rust + `enigo`/`windows` é mais robusto), (c) quer binary pequeno e installer assinável, e (d) oferece hotkey/tray/single-instance/autostart/updater oficiais sem DIY. O custo é não poder usar `faster-whisper` in-process — mas whisper.cpp via `whisper-rs` compensa (latência sub-segundo warm, ~1 GB RAM no small). Python seria melhor apenas se a prioridade fosse qualidade-latitude máxima e accept de um binary maior.

### 2.2 Backends Whisper comparados

| | faster-whisper | whisper.cpp | openai/whisper |
|---|---|---|---|
| Install footprint (CPU) | ~55–70 MB | ~5 MB binary + modelo | ~220–250 MB (PyTorch) |
| CPU speed (small, 13 min, i7-12700K) | 2m37s (fp32) / 1m42s (int8) | **2m05s (fp32)** | 6m58s |
| CPU RAM (small) | 2257 MB (fp32) / 1477 MB (int8) | **1049 MB** | 2335 MB |
| GPU speed (large-v2, fp16) | **17s (batched)** / 1m03s | 1m05s | 2m23s |
| GPU vendors | NVIDIA (CUDA) | NVIDIA/AMD/Intel (CUDA/Vulkan/ROCm/OpenVINO) | NVIDIA |
| Sistema ffmpeg? | Não (PyAV bundled) | Só p/ formatos não-WAV | Sim |
| VAD | Silero (Python) | Silero nativo | Não |
| Integração Rust | subprocess/HTTP apenas | **whisper-rs (FFI in-process)** | impraticável |
| Integração Python | nativo (melhor) | pywhispercpp ou subprocess | nativo mas pesado |
| Latência warm (5s clip, small, CPU) | ~0.5–1 s | **~0.3–0.7 s** | ~2.5–4 s |

**Veredito**: Para Tauri/Rust, **whisper.cpp via `whisper-rs`** — in-process (sem startup Python), latência sub-segundo warm, RAM mais baixa, Vulkan → qualquer GPU, VAD nativo sem Python.

⚠️ **Caveat supply-chain**: o repo GitHub `tazz4843/whisper-rs` foi **arquivado em 30 jul 2025** (migrado para `codeberg.org/tazz4843/whisper-rs`). Continua ativo (0.16.0 publicado em jun/2026). Mitigação: usar o crate via `crates.io` (versão publicada) ou apontar para Codeberg; fallback de longo prazo é FFI direto em `whisper.h` (2 arquivos) ou `whisper-server.exe` via localhost HTTP.

### 2.3 Inserção de texto em janelas arbitrárias

| Método | Browsers | Terminais | VS Code | Office | Slack/Discord/Teams | Jogos DirectX | UAC/elevado |
|---|---|---|---|---|---|---|---|
| `SendInput` Unicode | ✅ | ✅ | ✅ | ✅ | ✅ | ⚠️ ignora | ❌ UIPI |
| Clipboard + Ctrl+V | ✅ | ✅ | ✅ | ✅ (pode popupar) | ✅ | ⚠️ sem bind | ❌ UIPI |
| UIA ValuePattern | ⚠️ SetValue substitui | ❌ read-only | ⚠️ Electron inconsistente | ⚠️ só TextPattern | ⚠️ inconsistente | ❌ | ❌ |
| `PostMessage(WM_CHAR)` | ❌ renderer OOP | ❌ sem HWND clássico | ❌ Electron | ❌ | ❌ | ❌ | ❌ |

**Veredito**: `SendInput` com `KEYEVENTF_UNICODE` (via `enigo.text()`) como **default** — funciona em tudo que importa, com Unicode/emoji via surrogate pairs. Para **textos longos** (>~200–500 chars), **clipboard paste com backup/restore de todos os formatos** (via `clipboard-win` enumerate). UIA útil só como pré-check (identificar tipo do controle focado antes de digitar) e verificação pós-inserção. `PostMessage(WM_CHAR)` descartado.

### 2.4 Modelos — requisitos de memória/disco (whisper.cpp)

| Modelo | Disco | RAM (CPU) | WER pt aprox | Quando usar |
|---|---|---|---|---|
| tiny | 75 MiB | ~273 MB | alto | máquinas muito fracas |
| base | 142 MiB | ~388 MB | ok | modo "rápido" |
| small | 466 MiB | ~852 MB | bom | opção leve via override |
| medium | 1.5 GiB | ~2.1 GB | muito bom | alta qualidade (GPU) |
| **large-v3** | **2.9 GiB** | **~3.9 GB** | **excelente** | **default do app (GPU Vulkan)** |
| small Q5_0 | ~270 MiB | ~700 MB | bom | tight de RAM |

Benchmarks (5s clip, warm): small em CPU i7 ~0.5–1 s; small em GPU ~0.2–0.5 s. Em Português o `small` já tem WER razoável; `medium` é visivelmente melhor mas exige GPU para sensação instantânea. **Default = large-v3** (melhor em code-switching/jargão); máquinas fracas podem apontar `WHISPER_MODEL_PATH` para `small`/`base`.

---

## 3. Arquitetura proposta

```
                       ┌──────────────── Tauri v2 process (Rust) ────────────────┐
                       │                                                         │
  Ctrl+Alt+Space ─────► tauri-plugin-global-shortcut  ──►  Recording FSM          │
                       │    (start / stop / cancel / busy)                        │
                       │                                          │              │
                       │                                          ▼              │
                       │            cpal (WASAPI) input stream → Vec<f32> 16k mono │
                       │            (optional hound WAV para log/replay)         │
                       │                                          │              │
                       │                                          ▼              │
                       │  whisper-rs 0.16 (whisper.cpp v1.9.x)                  │
                       │    • WhisperContext + WhisperState (residente)          │
                       │    • Silero VAD para trimar silêncio                    │
                       │    • features: vulkan (default; CPU fallback autom.)    │
                       │    • language=pt, beam_size=5, temperature fallback      │
                       │                                          │              │
                       │                                          ▼              │
                       │  Injeção de texto (injetor thread):                     │
                       │    if len(text) <= ~200:  enigo.text(...) [SendInput]  │
                       │    else:                   arboard set + enigo Ctrl+V │
                       │                            + clipboard-win backup/restore │
                       │    (captura GetForegroundWindow ao iniciar gravação)   │
                       │                                                         │
  Tray (core tray-icon) ◄── tauri::tray::TrayIconBuilder + Menu                │
  Plugins: autostart, single-instance, updater, notification                 │
                       └─────────────────────────────────────────────────────────┘
                                   Modelo default ggml-large-v3.bin em
                                   %LOCALAPPDATA%\WhisperSpeech\models\;
                                   bundle no installer vs. download on-demand
                                   é decisão da Fase 6
```

### Fluxo de execução (cada utterance)

1. Usuário pressiona `Ctrl+Alt+Space` → handler do `tauri-plugin-global-shortcut` dispara.
2. **Captura `GetForegroundWindow` + `GetWindowThreadProcessId`** e guarda (alvo da inserção).
3. **Inicia stream cpal** (16 kHz, mono, f32) e acumula samples em `Arc<Mutex<Vec<f32>>>`.
4. **Estado do tray** muda para "recording" (ícone vermelho + tooltip "Gravando…").
5. Usuário pressiona `Ctrl+Alt+Space` de novo → para stream, finaliza samples.
6. **Silero VAD** trima silêncio das pontas (built-in no whisper-rs).
7. **Inference** em thread dedicada (não bloqueia o event loop): `state.full(params, &samples)`.
8. Concatena segmentos em `String`.
9. **Injeção**: se janela focada atual == janela capturada no passo 2, restaura foco se necessário; escolhe SendInput (curto) ou clipboard paste (longo); digita o texto.
10. **Notificação** (opcional) com preview da transcrição.
11. Estado do tray volta a "idle".

### Estados do FSM de gravação

```
IDLE ──hotkey──► RECORDING ──hotkey──► TRANSCRIBING ──done──► IDLE
                       │                      │
                       └──hotkey long──► CANCEL
```

---

## 4. Stack técnico concreto

### `src-tauri/Cargo.toml` (essencial)

```toml
[package]
name = "whisper-speech"
version = "0.1.0"
edition = "2021"

[build-dependencies]
tauri-build = { version = "2", features = [] }

[dependencies]
tauri = { version = "2", features = ["tray-icon"] }
tauri-plugin-global-shortcut = "2"
tauri-plugin-clipboard-manager = "2"   # opcional para UI
tauri-plugin-autostart = "2"
tauri-plugin-single-instance = "2"
tauri-plugin-updater = "2"
tauri-plugin-notification = "2"
tauri-plugin-dialog = "2"             # pickers p/ settings (model dir)
tauri-plugin-fs = "2"                  # escanear modelos

# Áudio
cpal = "0.18"          # WASAPI input
hound = "3.5"          # WAV (log/replay opcional)
rubato = "0.16"        # resample se device não suportar 16k nativo

# Whisper
whisper-rs = "0.16"    # feature vulkan default (CPU fallback); cuda opt-in p/ NVIDIA

# Injeção de texto
enigo = "0.6"          # SendInput Unicode (text())
arboard = "3.6"        # clipboard paste path
clipboard-win = "5.4"  # backup/restore de todos os formatos do clipboard
windows = { version = "0.61", features = [
  "Win32_UI_Input_KeyboardAndMouse",
  "Win32_UI_WindowsAndMessaging",
  "Win32_Foundation",
  "Win32_Graphics_Gdi",
] }

# Config / util
serde = { version = "1", features = ["derive"] }
serde_json = "1"
dirs = "5"              # LOCALAPPDATA
anyhow = "1"
thiserror = "1"
tracing = "0.1"
tracing-subscriber = "0.3"
reqwest = { version = "0.12", features = ["blocking", "stream"] }   # download modelo
tokio = { version = "1", features = ["full"] }                       # async runtime
sha2 = "0.10"          # checksum do modelo

[features]
default = ["vulkan"]
vulkan = ["whisper-rs/vulkan"]
cuda = ["whisper-rs/cuda"]

[profile.release]
lto = true
opt-level = "s"
panic = "abort"
strip = true
```

### `src-tauri/tauri.conf.json` (essencial)

```json
{
  "$schema": "https://schema.tauri.app/config/2",
  "productName": "WhisperSpeech",
  "version": "0.1.0",
  "identifier": "com.whisperspeech.app",
  "build": {
    "frontendDist": "../ui/dist",
    "devUrl": "http://localhost:5173",
    "beforeDevCommand": "npm run dev",
    "beforeBuildCommand": "npm run build"
  },
  "app": {
    "windows": [
      { "label": "settings", "title": "WhisperSpeech", "width": 480, "height": 560, "visible": false }
    ],
    "security": { "csp": null }
  },
  "bundle": {
    "active": true,
    "targets": ["nsis", "msi"],
    "resources": [],
    "externalBin": [],
    "icon": ["icons/icon.ico"],
    "windows": {
      "webviewInstallMode": { "type": "downloadBootstrapper" }
    }
  },
  "plugins": {
    "updater": { "active": true, "endpoints": [] }
  }
}
```

### `src-tauri/capabilities/default.json`

Permitir: `global-shortcut:allow-register`, `global-shortcut:allow-unregister`, `clipboard-manager:allow-write-text`, `notification:allow-notify`, `updater:allow-check`, `fs:allow-read`, `dialog:allow-open`.

---

## 5. Estrutura de diretórios proposta

```
whisper-speech/
├── src-tauri/
│   ├── Cargo.toml
│   ├── tauri.conf.json
│   ├── build.rs
│   ├── capabilities/
│   │   └── default.json
│   ├── icons/
│   │   ├── icon.ico            # tray + janela
│   │   ├── icon-recording.ico  # estado gravando
│   │   └── icon-error.ico
│   └── src/
│       ├── main.rs             # Tauri entry: setup plugins, tray, hotkey, state
│       ├── app_state.rs        # AppState (FSM, modelo carregado, configs)
│       ├── config.rs           # carregar/salvar settings.json
│       ├── audio.rs            # cpal capture, hound (opcional), resample
│       ├── whisper.rs          # wrapper whisper-rs: load, transcribe, VAD
│       ├── injection.rs        # enigo + arboard + clipboard-win + SendInput direto
│       ├── hotkey.rs           # handler global-shortcut, FSM de gravação
│       ├── tray.rs              # TrayIconBuilder + menu (Settings / Pause / Quit)
│       ├── model_download.rs   # download ggml .bin do HuggingFace + checksum
│       └── window_target.rs    # GetForegroundWindow + GetGUIThreadInfo p/ alvo
├── ui/                         # frontend da janela de settings (React + Vite + TS)
│   ├── index.html
│   ├── src/
│   │   ├── main.tsx
│   │   ├── App.tsx
│   │   └── components/         # HotkeyPicker, ModelPicker, LanguagePicker, etc.
│   ├── package.json
│   ├── vite.config.ts
│   └── tsconfig.json
├── scripts/
│   ├── build-windows.sh       # build com cross-comp (cargo-xwin) opcional
│   └── sign.ps1               # assinatura do installer
├── models.txt                  # SHAs e URLs oficiais dos ggml models
├── package.json                # workspace raiz p/ ui
└── README.md
```

---

## 6. Detalhes de implementação por módulo (resumo)

### 6.1 `audio.rs` — captura
- Enumerar `cpal::default_input_device()`; construir stream com `SampleRate(16000)`, 1 canal, `SampleFormat::F32`.
- Se device não aceitar 16k/mono nativo: capturar no default e resample com `rubato` (SincFixedIn).
- Callback acumula samples em `Arc<Mutex<Vec<f32>>>` até sinal de stop.
- Tratar erro de device (USB mic desconectado) via `StreamError` callback: parar gravação + notificar.
- Opcional: salvar WAV com `hound` para log/replay (configurável em settings).

### 6.2 `whisper.rs` — inferência
- Carregar `WhisperContext` **uma vez** no startup (ou lazy, na 1ª transcrição) a partir do caminho do modelo selecionado. Manter `Arc<Mutex<WhisperContext>>` + criar `WhisperState` novo por transcrição.
- Configurar `FullParams`: `set_language("pt")`, `set_translate(false)`, `set_n_threads(n)`, `set_beam_size(5)`, habilitar VAD (`set_vad` ou usar `WhisperVadContext` separado para trim pré-inference).
- Rodar `state.full(params, &samples)` em `tauri::async_runtime::spawn_blocking` ou thread dedicada — nunca bloquear event loop.
- Concatenar segmentos (`state.full_get_segment_text(i)`) em uma `String`.
- Retornar `TranscriptionResult { text: String, segments: Vec<Segment>, elapsed: Duration }`.

### 6.3 `injection.rs` — injeção de texto
- `fn inject(text: &str, target: WindowTarget) -> Result<()>`:
  - Se `text.len() > N` (N configurável, default 200): ir por clipboard.
    - `clipboard-win` enumera todos os formatos atuais e guarda (bytes + format id).
    - `arboard` seta `text`.
    - `enigo` pressionar `Ctrl+V` (4 INPUTs: Ctrl down, V down, V up, Ctrl up).
    - `Sleep(120ms)` (configurável).
    - Restaurar clipboard original via `clipboard-win` (re-SetClipboardData cada formato).
  - Senão: `enigo.text(text)` (uma chamada `SendInput` com array de todos os chars como `KEYEVENTF_UNICODE`, com surrogate pairs para astrais, e `\n`→VK_RETURN, `\t`→VK_TAB).
  - Antes de injetar: garantir que a janela alvo (capturada no início da gravação) ainda é o foreground. Se não: `SetForegroundWindow(target_hwnd)`. Se falhar (UIPI / minimizada), logar e abortar com notificação.
  - Para SendInput de texto longo (chunking): dividir em batches de 256 INPUTs com `Sleep(2ms)` entre batches para apps lentos.

### 6.4 `hotkey.rs` — FSM
- Handler `tauri-plugin-global-shortcut`:
  - `Pressed` em `IDLE` → `start_recording()`.
  - `Pressed` em `RECORDING` → `stop_and_transcribe()` (spawna task).
  - `Pressed` em `TRANSCRIBING` → ignora (ou cancela se long-press, futuro).
- Watchdog: a cada 30s, verificar se o shortcut ainda está registrado; re-registrar se necessário.
- Se `register()` falhar (conflito com outro app): notificar usuário e sugerir mudar a combinação.

### 6.5 `tray.rs`
- `TrayIconBuilder::new().icon(icon_idle).tooltip("WhisperSpeech — pronto")`.
- Menu: `Settings…`, `Pause hotkey` (toggle), `Sobre`, `Sair`.
- `on_tray_icon_event`: `DoubleClick` → toggle da janela settings.
- Atualizar ícone/tooltip conforme FSM (idle / recording / transcribing / error).

### 6.6 `model_download.rs`
- Fontes: `https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-{model}.bin` (verificar SHA256 contra `models.txt` versionado).
- Salvar em `dirs::data_local_dir()/"WhisperSpeech"/"models"/ggml-{model}.bin`.
- UI de progresso (Tauri event para o frontend) com retry/resume.
- Após download: `state.full(...)` com um sample de teste para validar o modelo.

### 6.7 `config.rs`
- Arquivo `%LOCALAPPDATA%\WhisperSpeech\settings.json`.
- Campos: `hotkey: String` (ex: "Ctrl+Alt+Space"), `model: String` (ex: "small"), `language: String` ("pt"), `device: "cpu" | "auto"`, `injection_method: "auto" | "typing" | "clipboard"`, `injection_threshold: u32`, `vad: bool`, `beam_size: u32`, `save_recordings: bool`, `autostart: bool`, `minimize_to_tray: bool`.
- Hot-reload via Tauri event quando salvo pela janela de settings.

### 6.8 `window_target.rs`
- `fn capture_foreground() -> Option<WindowTarget>`: `GetForegroundWindow` → `GetWindowThreadProcessId` → `GetGUIThreadInfo` (para `hwndFocus`).
- `fn restore_focus(target: &WindowTarget)`: `SetForegroundWindow(hwnd)`; se falhar, fallback: `keybd_event(VK_MENU)` para forçar foreground-rollback.
- Tratar UIPI: se target é elevado e nós não somos, abortar com notificação "não é possível digitar em janela elevada".

---

## 7. UI (janela de settings)

Mínima, ~480×560 px. Seções:
1. **Hotkey**: botão "Pressione uma combinação…" captura próxima chord.
2. **Modelo**: dropdown (tiny/base/small/medium/**large-v3**) com badge de tamanho estimado em disco/RAM; botão "Baixar" ao lado dos não-instalados; botão "Selecionar arquivo .bin…" (dialog).
3. **Idioma**: dropdown (pt, en, es, auto-detect).
4. **Dispositivo**: `cpu` | `auto (vulkan)`. Aviso se GPU não detectada.
5. **Injeção de texto**: radio (Auto / Sempre digitar / Sempre colar); slider "limiar para colar (chars)"; checkbox "Salvar gravações em disco".
6. **Geral**: autostart no login, minimizar para tray, verificar atualizações.
7. **Sobre**: versão, links, log.

**Framework**: **React + Vite + TypeScript** (`@tauri-apps/api` para invocar comandos Rust). Componentes: `HotkeyPicker`, `ModelPicker`, `LanguagePicker`, `InjectionSettings`, `GeneralSettings`.

---

## 8. Distribuição / empacotamento

- **Installer**: NSIS (`perUser`, sem admin) — cross-compilável do Linux via `cargo-xwin` (LLVM/LLD). MSI opcional.
- **WebView2**: `downloadBootstrapper` (0 MB extra em Win10/11 que já têm runtime).
- **Modelo bundleado**: default é `ggml-large-v3.bin` (~2,9 GiB). Bundle no installer (~3 GB) vs. download on-demand na 1ª execução é **decisão pendente da Fase 6** (não implementada agora). Outros modelos (tiny/base/small/medium) opcionais, baixados da HuggingFace a partir da janela de settings.
- **VC++ Redistributable**: necessário (whisper.cpp linka com MSVC runtime). Hook NSIS `NSIS_HOOK_POSTINSTALL` para instalar silenciosamente.
- **Assinatura**: assinar o installer (`tauri` config `windows.certificateThumbprint`). Sem assinatura, SmartScreen + AV heurísticas (app que captura áudio + simula keystroke) vão flaggear.
- **Build matrix** (uma build default cobre tudo):
  - `whisper-speech-x.y.z-win64.exe` (default; `vulkan` feature → GPU AMD/Intel/NVIDIA com fallback automático para CPU)
  - `whisper-speech-x.y.z-win64-cuda.exe` (opcional; build alternativo NVIDIA-only, precisa CUDA toolkit — só se benchmarks justificarem)
- **Auto-update**: `tauri-plugin-updater` apontando para um endpoint (Github releases estática) com JSON de versionamento.

---

## 9. Roadmap de implementação (fases)

### Fase 0 — Setup (1–2h)
- `cargo create-tauri-app` (React + Vite + TS), ajustar `tauri.conf.json`, `Cargo.toml` com deps essenciais.
- Estrutura de diretórios, `git init`, `.gitignore`, `README.md` placeholder.

### Fase 1 — Áudio + Whisper (proof-of-concept, ~1 dia)
- `audio.rs`: cpal 16k mono f32, acumular em buffer, salvar WAV via `hound`.
- `whisper.rs`: carregar `WhisperContext` a partir de `ggml-base.bin` local, transcrever WAV hardcoded, printar texto no console.
- **Aceitação**: cargo run → grava 5s → printa transcrição no terminal.

### Fase 2 — Hotkey + FSM + injection (~1 dia)
- `hotkey.rs`: registrar `Ctrl+Alt+Space` via `tauri-plugin-global-shortcut`, FSM start/stop.
- `injection.rs`: `enigo.text()` em `notepad.exe` aberto.
- **Aceitação**: com notepad focado, hotkey → fala → texto aparece no notepad.

### Fase 3 — Tray + estado visual (~meio dia)
- `tray.rs`: ícone idle/recording/error, menu, toggle janela settings.
- Notificações do Windows em transições de estado.

### Fase 4 — Clipboard fallback + alvo de janela (~meio dia)
- `window_target.rs`: captura/restore foreground.
- `injection.rs`: path clipboard com backup/restore via `clipboard-win`, threshold configurável.
- Testes em browser, VS Code, Windows Terminal, Word, Slack.

### Fase 5 — VAD + configs + primeira-run experience (~1 dia)
- Silero VAD para trimar silêncio.
- `config.rs` + `settings.json`.
- `model_download.rs` com progresso UI.
- Janela de settings (React) completa.

### Fase 6 — Empacotamento + auto-update (~1 dia)
- Validar build default com `vulkan` feature (CPU fallback); build `cuda` alternativo só se benchmarks justificarem.
- Bundle do modelo default `ggml-large-v3.bin` (ou download on-demand — decisão pendente) via `bundle.resources`; NSIS config, `cargo-tauri bundle`, assinatura, hooks VCRedist.
- `tauri-plugin-updater` endpoint.

### Fase 7 — Polish (~flexível)
- Single-instance, autostart.
- Log/telemetry local (opt-in).
- Internacionalização da UI (pt/en).
- Tratamento de edge cases: device change mid-recording, UIPI warning, hotkey conflict UI.

---

## 10. Riscos e mitigações

| Risco | Probabilidade | Mitigação |
|---|---|---|
| `whisper-rs` estagnar (maintainer único, já migrou GitHub→Codeberg) | Média | Usar crates.io (0.16.0 publicado). Fallback: FFI direto em `whisper.h` (2 arquivos) ou `whisper-server.exe` via HTTP local. |
| UIPI impede digitar em janelas elevadas (UAC, alguns admin tools) | Alta | Documentar; opcionalmente oferecer modo "executar como admin" com aviso. |
| Jogos DirectInput ignoram `SendInput` Unicode | Alta | Fora de escopo v1; futuro: opção por scancodes (`KEYEVENTF_SCANCODE`). |
| SmartScreen/AV flaggear app que simula keystrokes + captura áudio | Alta | Assinar installer; documentar publicamente; enviar para MS para whitelist. |
| Device de áudio não suporta 16k/mono nativo | Baixa | Resample com `rubato`. |
| Conflito de hotkey com outro app | Média | Detectar falha em `register()` e abrir settings para usuário mudar. |
| Latência alta em CPU fraco (celeron) ou GPU Pascal | Média | Default agora é `large-v3`; medir no teste manual e, se necessário, usar `large-v3-turbo`/`q5_0` ou voltar a `small` via `WHISPER_MODEL_PATH`; benchmark no UI. |
| Installer grande (~3 GB com `large-v3` bundleado) | Alta | Decisão pendente da Fase 6: bundle vs. download on-demand na 1ª execução. NSIS `perUser` sem admin. |

---

## 11. Próximos passos imediatos (após aprovação)

1. Setup ambiente dev no **Windows nativo**: MSVC Build Tools, WebView2 runtime, Rust `stable-msvc`, Node.js, `cargo install tauri-cli --locked`. (Opcional: VS Code/RustRover; WSL2 só para editor/shell acessando `/mnt/c/...`.)
2. `Fase 0` do roadmap: `cargo create-tauri-app` (React + Vite + TS), ajustar `tauri.conf.json`, `Cargo.toml` com deps essenciais, `git init`.
3. `Fase 1`: proof-of-concept de áudio (cpal) + whisper (whisper-rs) funcionando no terminal Windows — gravar 5s e printar transcrição.

---

## Referências (fontes verificadas em 31 jul 2026)

- Tauri v2: <https://v2.tauri.app/concept/architecture/>, <https://v2.tauri.app/plugin/global-shortcut/>, <https://v2.tauri.app/learn/system-tray/>, <https://v2.tauri.app/distribute/windows-installer/>
- `whisper-rs` 0.16.0 (crates.io): <https://docs.rs/whisper-rs/latest/whisper_rs/> · repo ativo: <https://codeberg.org/tazz4843/whisper-rs>
- whisper.cpp v1.9.1: <https://github.com/ggml-org/whisper.cpp> (tabela de memória por modelo, VAD, GPU backends)
- faster-whisper (SYSTRAN): <https://github.com/SYSTRAN/faster-whisper> (benchmarks de comparação)
- `enigo` 0.6.1: <https://docs.rs/enigo/latest/enigo/> · código-fonte confirma `KEYEVENTF_UNICODE` + surrogate pairs: <https://github.com/enigo-rs/enigo/blob/main/src/win/win_impl.rs>
- `arboard` 3.6.1: <https://docs.rs/arboard/latest/arboard/>
- `clipboard-win` 5.4: <https://docs.rs/clipboard-win/latest/clipboard_win/>
- Microsoft Learn `SendInput` / `KEYBDINPUT` / `KEYEVENTF_UNICODE`: <https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-sendinput>, <https://learn.microsoft.com/en-us/windows/win32/api/winuser/ns-winuser-keybdinput>
- `cpal` 0.18.1 (WASAPI): <https://docs.rs/cpal/latest/cpal/> · `hound` 3.5.1 (WAV): <https://docs.rs/hound/latest/hound/>

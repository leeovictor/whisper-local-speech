# Spec — Modelo default `large-v3` + `initial_prompt` opcional

- **Data**: 2026-09-12
- **Status**: design aprovado, aguardando revisão do spec
- **Escopo**: troca do modelo default do app de `small` para `large-v3`, mais suporte opcional a `initial_prompt` via variável de ambiente

## 1. Contexto e problema

O app carrega hoje, hardcoded, `ggml-small.bin` (`src-tauri/src/app_state.rs`). O usuário relata erros de transcrição em:

- **palavras em inglês** faladas no meio do português (code-switching);
- **termos técnicos e siglas** (jargão).

O `small` tem WER bom em português geral, mas é fraco exatamente nesses dois casos. O `docs/PLAN.md` já previa `medium`/`large-v3` como opções de "alta qualidade (GPU)"; a máquina do usuário tem GTX 1070 (8 GB VRAM, Vulkan) e 16 GB de RAM, o que comporta o `large-v3` com folga. Não existe hoje `config.rs`, `model_download.rs` nem `ModelPicker`; o modelo é resolvido por `default_model_path()` com override pela env var `WHISPER_MODEL_PATH`.

## 2. Objetivo e critérios de sucesso

**Objetivo**: melhorar a transcrição dos casos acima trocando o modelo default para `large-v3` e permitindo enviesar vocabulário com um `initial_prompt` opcional, sem introduzir config UI nem downloader.

**Critérios de sucesso**:

1. O app inicia e transcreve usando `ggml-large-v3.bin` por default.
2. `WHISPER_MODEL_PATH` continua funcionando como override (inclusive para voltar ao `small`).
3. Termos técnicos/siglas e palavras em inglês antes errados passam a sair corretos (ou claramente melhores) no teste manual.
4. Com `WHISPER_INITIAL_PROMPT` definido, o prompt é aplicado; sem a variável (ou vazia), o comportamento é idêntico ao atual.
5. Latência de fala curta (~5–10 s) permanece aceitável para uso interativo (meta: idealmente < ~3 s de inferência warm no GTX 1070; a medir no teste manual).

## 3. Decisões

| Decisão | Escolha | Justificativa |
|---|---|---|
| Modelo default | `ggml-large-v3.bin` | Melhor qualidade para pt + code-switching; cabe na VRAM/RAM atuais. |
| Origem do arquivo | `https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-large-v3.bin` | Fonte oficial já usada pelo projeto. |
| Escopo | Troca simples do default | Menor mudança; alinhado ao estágio atual (sem UI de config). |
| `initial_prompt` | Opcional, via `WHISPER_INITIAL_PROMPT` | Ataca sigla/jargão/inglês sem hardcode e sem rebuild para editar. |

**Artefato já providenciado**: `%LOCALAPPDATA%\WhisperSpeech\models\ggml-large-v3.bin` baixado e verificado.

- Tamanho: 3.095.033.483 bytes (2,88 GiB)
- SHA256: `64d182b440b98d5203c4f9bd541544d84c605196c4f7b845dfa11fb23594d1e2` (confere com o publicado no HuggingFace)

## 4. Mudanças por arquivo

### 4.1 `src-tauri/src/app_state.rs`

- `default_model_path()`: trocar `"ggml-small.bin"` por `"ggml-large-v3.bin"`.
- Nenhuma outra mudança; override por `WHISPER_MODEL_PATH` permanece.

### 4.2 `src-tauri/src/lib.rs`

- Atualizar a mensagem de erro/instruções de download do startup para `ggml-large-v3.bin` (linha do `Invoke-WebRequest`).

### 4.3 `src-tauri/src/whisper.rs`

- `WhisperOpts` ganha o campo `pub initial_prompt: Option<String>`; `Default` → `None`.
- Em `transcribe`, após `set_language`/`set_translate`: se o prompt normalizado for `Some(p)`, chamar `params.set_initial_prompt(p)`.
  - API confirmada no whisper-rs 0.16.0: `FullParams::set_initial_prompt(&mut self, initial_prompt: &str)` (panica em null byte — env vars do Windows não contêm null).
- Helpers novos, puros e testáveis:
  - `pub fn normalize_prompt(prompt: Option<String>) -> Option<String>` — retorna `None` para `None`, string vazia ou só whitespace; caso contrário devolve o texto trimado.
  - `pub fn initial_prompt_from_env() -> Option<String>` — lê `WHISPER_INITIAL_PROMPT` e delega para `normalize_prompt`.
- Testes unitários novos:
  - `opts_default` passa a assertar `initial_prompt == None` (ajustar teste existente).
  - `normalize_prompt` com `None`, vazio, whitespace → `None`; com texto → trim.
  - (Sem teste unitário de `initial_prompt_from_env` para evitar env global mutável em paralelo; a lógica testável está em `normalize_prompt`.)

### 4.4 `src-tauri/src/hotkey.rs`

- No call site de `transcribe` (branch `FsmState::Recording`): montar
  `WhisperOpts { initial_prompt: crate::whisper::initial_prompt_from_env(), ..WhisperOpts::default() }`.

### 4.5 `src-tauri/src/bin/stt_poc.rs`

- Adicionar `initial_prompt: whisper_speech_lib::whisper::initial_prompt_from_env()` ao struct literal (senão não compila).
- `DEFAULT_MODEL` permanece `ggml-base.bin`: é ferramenta de dev e aceita `WHISPER_MODEL_PATH` para apontar ao large-v3.

### 4.6 Documentação

- `AGENTS.md`: linha "Default model: `small`" → `large-v3`.
- `docs/PLAN.md`: atualizar referências de default em §1 (tabela de decisões), §2.4 (tabela de modelos), §3 (diagrama/descrição do bundle), §7 (lista do ModelPicker), §8 (bundle do installer) e §10 (risco de latência/installer), deixando claro que o default agora é `large-v3`. O bundle do installer (Fase 6) passa a mirar `large-v3` (~2,9 GiB) ou download on-demand — decisão final da Fase 6, registrada como pendência, **não** implementada aqui.
- `models.txt`: registrar URL e SHA256 verificados do `ggml-large-v3.bin`.

## 5. Não-objetivos

- `ModelPicker` / UI de settings.
- `config.rs` / `settings.json`.
- `model_download.rs` com progresso/checksum em runtime.
- Bundle do modelo no installer (Fase 6).
- Quantização (`q5_0`, `q8_0`) ou `large-v3-turbo`.
- Ajuste de VAD, beam size ou outros parâmetros de decoding.
- Suite/benchmark automático comparando modelos.

## 6. Riscos e contingência

| Risco | Probabilidade | Mitigação |
|---|---|---|
| Latência maior que o tolerado no GTX 1070 (Pascal sem tensor cores) | Média | Medir no teste manual; contingência documentada: `ggml-large-v3-turbo.bin` (~1,6 GiB, decoder enxuto) ou `ggml-large-v3-q5_0.bin` — troca só do arquivo, sem código. |
| Consumo de RAM/VRAM | Baixa | ~3–4 GB; cabe nos 16 GB RAM / 8 GB VRAM. |
| `initial_prompt` causar repetição/alucinação ou vazar palavra do prompt | Baixa | Default vazio; edição por env var sem rebuild; basta limpar a variável. |
| Regressão em transcrição geral | Baixa | Teste de integração com fixtures comparando texto antes/depois (manual/ignorado). |

## 7. Verificação

### 7.1 No WSL2 (permitido)

- `cargo fmt` e revisão de sintaxe via LSP.
- Conferir que `docs/PLAN.md`, `AGENTS.md` e `models.txt` não têm mais o default antigo.

### 7.2 No Windows nativo (obrigatório; deferir)

```powershell
$env:CARGO_TARGET_DIR = "C:\Users\leona\wt"

# Testes puros
cargo test --lib whisper::tests

# Integração com modelo real (large-v3) + fixtures
$env:WHISPER_TEST_MODEL = "$env:LOCALAPPDATA\WhisperSpeech\models\ggml-large-v3.bin"
$env:WHISPER_TEST_VAD_MODEL = "$env:LOCALAPPDATA\WhisperSpeech\models\ggml-silero-vad.bin"
cargo test --test whisper_integration -- --ignored --nocapture

# Runtime
npm run tauri dev
```

Roteiro manual no app:

1. Transcrever frase com siglas/termos (ex.: "faz o deploy da API no backend e abre um pull request").
2. Repetir com `$env:WHISPER_INITIAL_PROMPT = "Transcrição técnica em português do Brasil. Termos: deploy, API, backend, pull request, runtime, commit."` antes do `npm run tauri dev`.
3. Comparar texto e latência; registrar se os termos-alvo saíram corretos.

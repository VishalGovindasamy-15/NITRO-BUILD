# Local voice and provider preview

This branch contains experimental M14 and M15 work. Keep it local while Sculta licensing is unresolved. Consult PROJECT_TRACKER.md for progression.

## Run on Linux

With the existing project toolchain, Python 3.12, uv and local Ollama installed, run these commands from the repository root. The model download is needed once. The verifier checks the upstream archive before extracting it and adjusts the streaming window metadata for local CPU use.

```sh
mkdir -p .cache
uv pip install --python .build/venv/bin/python sherpa-onnx==2.0.4 onnx==1.24.0 numpy==2.5.5 text2num==3.1.0
curl --fail --location https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/sherpa-onnx-nemo-parakeet-unified-en-0.6b-int8-streaming-240ms.tar.bz2 -o .cache/parakeet.tar.bz2
.build/venv/bin/python -m tools.prepare_parakeet
sha256sum -c gates/speech-model.sha256
npm --prefix web ci
npm --prefix web run build
cargo build --release --locked -p nitro-host
NITRO_PORT=3211 target/release/nitro-host
```

Open http://127.0.0.1:3211 in Chrome. One editor and microphone session share a single in-memory project per server. Run only on a trusted machine. The server binds to loopback. Other local clients can operate the same project and use connected accounts.

## Select a provider

Open the model selector above the viewport. Google Gemini appears first. The editor starts on local Ollama until you explicitly select a cloud model.

- Gemini uses a [Google AI Studio API key](https://aistudio.google.com/apikey). Paste it only into the password field and choose Load models. Select a model, review the disclosure and choose Use model. A Gemini consumer subscription does not authenticate this route.
- Local Ollama reads installed models from 127.0.0.1 port 11434. Choose Load models and select an installed model. The initial selection is qwen2.5-coder:7b.
- ChatGPT uses a separate browser authorization window for eligible plans. Load models after login. Sign in again after expiration. Live authorization is unverified.

The host keeps credentials in process memory. A nonsecret installation identifier for ChatGPT is stored in .build. Disconnect or exit the server to remove the connection. Existing in-flight requests may finish. Cloud inference transmits prompts and potentially scene context. Continuous mode may submit multiple paid requests during a single utterance. Cancellation cannot retract information already sent. Microphone PCM stays on the local machine.

## Voice and corrections

Click the mic and pause to review an English transcript before Build. Choose Continuous before starting the mic to see provisional changes as you speak. Say “stop” to stop capture and let the last requested draft finish. Cancel discards the draft. Accept closes capture and commits the displayed result. Undo reverses the last accepted group. Verify units and geometry before accepting. The workflow remains experimental, especially for coordinates, names and decimal corrections.

## Source reuse

The host adapts the MIT-licensed [OpenBot revision](https://github.com/CopilotKit/OpenBot/tree/9d046e09c3b1087fad8852f543d9f67b4ccffbd8/desktop/src-tauri/src) provider catalogue, OAuth helpers, ChatGPT sign-in and loopback listener. The Svelte picker uses the Google preset copied from shared/ai-providers.ts, endpoint helpers and readiness logic adapted from desktop/src/http-endpoint-url.ts and ProviderPicker.tsx. NITRO implements the surrounding Svelte UI and streaming transport. No OpenBot process is required. See [license](licenses/OpenBot-MIT.txt).

Freefall early-pause detection and DeskDive audio level handling remain in tools/early.py and crates/host/src/speech.rs. The running recognizer uses [Parakeet Unified EN 0.6B](https://huggingface.co/nvidia/parakeet-unified-en-0.6b) through the sherpa-onnx INT8 streaming export. The model is cached locally and excluded from Git.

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
NITRO_PORT=3212 target/release/nitro-host
```

Open http://127.0.0.1:3212 in Chrome. One editor and microphone session share a single in-memory project per server. Run only on a trusted machine. The server binds to loopback. Other local clients can operate the same project and use connected accounts.

## Select a provider

Open the model selector above the viewport. Gemini plan appears first. The editor starts on local Ollama until you explicitly select a cloud model.

- Gemini plan uses the optional Google Antigravity CLI. Choose Sign in with Google, finish the CLI onboarding in the browser, then select Load models, choose a Gemini model and approve the modeling disclosure. Use saved sign-in reconnects a previously authorized NITRO profile. This flow does not copy accounts from other applications.
- Gemini API uses a [Google AI Studio API key](https://aistudio.google.com/apikey). Paste it only into the password field and choose Load models. Select a model, review the disclosure and choose Use model. A Gemini consumer subscription does not authenticate this route.
- Local Ollama reads installed models from 127.0.0.1 port 11434. Choose Load models and select an installed model. The initial selection is qwen2.5-coder:7b.
- ChatGPT uses a separate browser authorization window for eligible plans. Load models after login. Sign in again after expiration. Live authorization is unverified.

The host keeps API keys and ChatGPT credentials in process memory. A nonsecret installation identifier for ChatGPT is stored in .build. Disconnect or exit the server to remove the active connection. Google CLI account files persist under .build/gemini-plan for reconnection. Disconnect does not revoke the Google authorization. Existing in-flight requests may finish. Cloud inference transmits prompts and potentially scene context. Continuous mode may submit multiple paid requests during a single utterance. Cancellation cannot retract information already sent. Microphone PCM stays on the local machine.

## Voice and corrections

Click the mic and pause to review an English transcript before Build. Choose Continuous before starting the mic to see provisional changes as you speak. Say “stop” or click Stop during a draft to freeze the visible layers for review. Cancel discards the draft. Accept closes capture and commits the displayed result. Undo reverses the last accepted group. Verify units and geometry before accepting. The workflow remains experimental, especially for coordinates, names and decimal corrections.

## Source reuse

The host adapts the MIT-licensed [OpenBot revision](https://github.com/CopilotKit/OpenBot/tree/9d046e09c3b1087fad8852f543d9f67b4ccffbd8/desktop/src-tauri/src) provider catalogue, OAuth helpers, ChatGPT sign-in and loopback listener. The Svelte picker uses the Google preset copied from shared/ai-providers.ts, endpoint helpers and readiness logic adapted from desktop/src/http-endpoint-url.ts and ProviderPicker.tsx. NITRO implements the surrounding Svelte UI and streaming transport. No OpenBot process is required. See [license](licenses/OpenBot-MIT.txt).

Freefall early-pause detection and DeskDive audio level handling remain in tools/early.py and crates/host/src/speech.rs. The running recognizer uses [Parakeet Unified EN 0.6B](https://huggingface.co/nvidia/parakeet-unified-en-0.6b) through the sherpa-onnx INT8 streaming export. The model is cached locally and excluded from Git.


## Optional Google subscription connector

The installed OpenBot 0.94.0 comes from [openbot-hub/openbot](https://github.com/openbot-hub/openbot/blob/v0.94.0/docs/architecture/providers.md#gemini). Its provider driver uses Google Antigravity ACP with personal Google OAuth. This is a different application from CopilotKit/OpenBot. The former has a PolyForm Noncommercial license. Its source was studied locally. NITRO independently implements the ACP protocol, with its own client identity and no imported account data.

The optional connector currently targets Linux x64. It requires Python 3.11 or later and bubblewrap. The isolated process can reach the network, has an empty workspace and uses a separate writable profile. NITRO declines ACP permission requests and aborts on tool calls. The core editor and other providers do not require this runtime. Never commit or distribute the downloaded runtime, profiles or credentials.

Install the exact [Google CLI release](https://github.com/google-antigravity/antigravity-cli/releases/tag/1.6.2) separately. Run from the repository root.

```sh
mkdir -p .cache/agy
curl -fL https://github.com/google-antigravity/antigravity-cli/releases/download/1.6.2/agy_cli_linux_x64.tar.gz -o .cache/agy/cli.tar.gz
echo '5d27b2b25f8a142815bf412d9a0bbde5e0cba4839f04616e6032f142b190736a  .cache/agy/cli.tar.gz' | sha256sum -c - && tar -xzf .cache/agy/cli.tar.gz -C .cache/agy
```

## Edge offline recognition

Select Edge offline in the voice selector in Edge Dev. The first microphone click may download the en-US model into the current browser profile. Speech stays local. Unsupported browsers report an error instead of using cloud speech. See [Microsoft setup instructions](https://learn.microsoft.com/en-us/microsoft-edge/web-ai/speech-recognition-api) for the optional feature flag.

The local Linux test machine already has a verified Edge Dev download and separate browser profile. Reopen with the following command.

```sh
.cache/edge-dev/opt/microsoft/msedge-dev/msedge --user-data-dir="$PWD/.build/edge-profile" --no-first-run --disable-sync --new-window http://127.0.0.1:3212
```

## Live layers and scene navigation

Continuous mode can show an approximate shape from partial speech. Check the revised draft after the sentence ends. Generated parts appear as complete records arrive. Rapid batches, including local room recipes, are paced for visibility. A preview does not establish the final dimensions.

Try “Create a 5 x 6 room with windows on two sides, a medium sofa in the corner and a glass table with a flower vase near the window.” The room recipe assumes metres. Supported relative placements and finishes are rule-based. Inspect the result for unsupported relationships.

Select a layer in the scene list. Properties shows its purpose, geometry, material, dimensions and related layers. Apply dimensions, finish or placement separately. Coordinates describe the centre in millimetres. Check the group option before moving an assembly. Try “make the selected layer red leather”.

Use Bottom to look up, Focus to frame a selection and Inside to enter the room. Drag to look around and use WASD and Q/E to move. Cutaway hides obstructing walls. Fit restores an overview.

## Google profiles

In Gemini plan, label a separate profile for each Google account. Sign in with Google for each new profile and confirm the chosen identity in the browser. Labels are local aliases. Switch profiles and reconnect using the selected saved sign-in. Only one profile is active at a time. Disconnect retains the saved sign-in. Log out locally clears the selected NITRO sign-in and leaves other profiles and the browser session intact. Keep .build private.

## Editing and exporting artifacts

Start the new build on another port with `NITRO_PORT=3213 target/release/nitro-host` to preserve an older in-memory workspace. Open http://127.0.0.1:3213. Separate hosts have separate scenes.

- Try “Create a table full of glass”, “Convert all the legs to wood” and “Convert all the legs to glass”. The plural instruction applies across matching legs in the workspace. Undo reverses a group edit. For one specific leg, click it and say “Make the selected layer brass”.
- Select a layer, choose Move and drag the handles. Click Layer to change the scope to Assembly. Assembly moves include dependent parts. The inspector accepts exact centre coordinates in mm. Apply finish also uses the assembly scope. To place a new part relative to a selection, try “Add a lamp on the selected layer”.
- Try “Create a steam engine with accurate gears” followed by “Add smoke on top of the engine”. This uses a fixed stationary engine study. The smoke is a separate static translucent mesh. The 24 and 36 tooth gears use a sampled involute profile with a nominal module of 6 mm. No motion, pressure, strength or manufacturing validation is supplied.
- Use Export GLB for the detailed scene in metres with millimetre layer metadata. Artifact exports a single HTML viewer for offline inspection, selection, orbit, zoom and exploded view. The viewer does not save edits. Both exports include all layers, including those hidden by Cutaway. They omit editor history and credentials.
- Rebuild with `npm --prefix web run build` to generate the offline template. To package a previously exported scene use `node web/artifact/package.mjs input.glb output.html`. The viewer uses the bundled Three.js GLTFLoader, OrbitControls and RoomEnvironment. The editor uses TransformControls, RoundedBoxGeometry, ExtrudeGeometry and GLTFExporter under the Three.js MIT license.
- Provider assemblies can specify up to 32 parts using the supported shapes. Detailed display geometry and GLB meshes use the layer detail field. The Rust geometry kernel continues to use primitive proxies for these shapes. Mesh detail does not certify fit or collision clearance. Verify unusual dimensions and placements manually.

## Global modeling guidance

The shared modeling skill lives in [skills/nitro-modeling/SKILL.md](../skills/nitro-modeling/SKILL.md). Use `$nitro-modeling` in a Codex session that has discovered the skill. It covers natural-language interpretation, geometry selection, surface continuity, scene edits and export inspection across domains.

The Rust host embeds the skill at compile time. Rebuild and restart the host after editing it. Keep the section headings used by `guidance` intact. Strict record and sizing requests receive the scene decisions with their existing output schema. Open-ended assemblies also receive shape planning and validation guidance. The longer editor checklist is for the skill user. Existing procedural commands run locally and need no provider prompt.

For open-ended assemblies the selected model receives up to 32 existing part summaries, prioritizing named parts and the resolved placement reference. Each summary includes ID, owner, primitive, size, centre and material. Choosing a cloud route sends those fields to the provider. Requests that reuse a support assembly's part IDs can be rejected before commit. Different IDs can still describe the same physical object. Inspect the draft before accepting it.

The skill guides geometry choices within the active tool's capabilities. It cannot create unsupported operations, guarantee model accuracy or establish engineering tolerances.

## Generation log

Click Log in the header to open the slide-out panel. Live follows the latest submitted modeling instruction. History shows the last 50 requests, including intermediate continuous speech drafts. Click a request to inspect its original text, resolved layer references, generated records, per-layer timeline, status and resulting changes. Commands handled entirely by the local geometry engine have no model response.

The panel stores text and timing in the current tab's memory. Reload or Clear removes the history. Save JSON downloads a copy that can contain sensitive user input, response text, layer names and dimensions. Review before sharing. No audio, provider credentials or internal system instructions are added to the exported log.

Provider time starts at the model call. The stream duration includes waiting for the first text and time spent processing returned fragments. The host measurement covers request execution after dispatch. Browser measurements run from submission through the first preview and the final WebGL render call. They exclude prior speech transcription and do not measure physical screen presentation. Streaming and geometry processing overlap, so these numbers should not be added together. Providers that buffer output may deliver a single chunk.

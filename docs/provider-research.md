# Provider source and eligibility preflight

Reviewed 2026-12-21. Research only: no provider enabled, credential read, paid request or user data upload.

| Source | Finding and V1 consequence |
| --- | --- |
| [OpenAI quickstart](https://developers.openai.com/siwc/quickstart) | Identity and optional eligible plan usage are separate permissions. Application eligibility and supported requests must be proven. |
| [OpenAI registration/sign-in](https://developers.openai.com/siwc/token-sharing-open-source/sign-in) | Register NITRO BUILD using the published flow; native host callbacks do not establish standalone web/mobile support. Do not borrow another app registration. Real M11 authorization, consent, expiry, refresh, revoke and usage tests remain mandatory. |
| [Gemini billing](https://ai.google.dev/gemini-api/docs/billing) | API use has its own project/tier/billing configuration. This source does not establish Gemini subscription reuse for this app. Plan unavailable until independent official eligibility proof; user-selected API access must label billing separately. |
| [OpenBot guide](https://open.bot/guides/use-chatgpt-or-claude-plan-ai-agent) | Describes its application and plans; cannot grant NITRO BUILD rights. The app source has an MIT license; separately licensed Intelligence and agent services are excluded. |
| [GitHub auto-merge](https://docs.github.com/en/pull-requests/how-tos/merge-and-close-pull-requests/automatically-merging-a-pull-request) | Enable per-PR automatic merge only with required checks/reviews enforced and successful. The repository setting alone is not CI proof. |
| [Docker Compose secrets](https://docs.docker.com/compose/how-tos/use-secrets/) | Grant secrets per service at runtime; do not bake keys into images. Implementation belongs to M09/M10. |
| [Web Workers](https://developer.mozilla.org/en-US/docs/Web/API/Web_Workers_API/Using_web_workers) | Workers provide a browser execution boundary for geometry, with explicit messages and termination. Validate native/WASM parity at M07. |

ChatGPT, Gemini and Claude plan support all remain unverified for the actual app/client/model/task. API-key, local endpoint and managed identities are independent route types. No plan is advertised as including ASR, vision or TTS without proof. Paid spend remains zero by default. ASR, conversational intent, deterministic geometry and optional TTS remain separate architectural contracts.

At M11 trace eligible OpenBot symbols through imports and tests, record owners/notices/modifications/excluded dependencies, then port the smallest compatible unit. No OpenBot application, external agent, MCP or AG-UI runtime is a V1 dependency.

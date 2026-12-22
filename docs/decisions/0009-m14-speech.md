# M14 local speech development

Status remains blocked. Synthetic WAVs provide repeatable diagnostics. They cannot certify live microphone behavior, real speakers or the normalized command gate.

## Reproduction

The desktop host uses an optional lazy Python worker in .build/venv. Prepare it from the repository root. Use the repository checkout of the pinned English streaming model (HF csukuangfj/sherpa-onnx-streaming-zipformer-en-2023-06-26 revision 672fbf1b30579d6585301139bb363f42a0ad4a24). Copy only the four files named in gates/speech-model.sha256 into .cache/asr. The worker checks each before loading. It accepts only local 16 kHz mono signed PCM and returns partial and final draft text. No audio is written or forwarded to a language provider.

```sh
uv venv --allow-existing .build/venv
uv pip install --python .build/venv/bin/python sherpa-onnx==2.0.4 numpy==2.5.5 scipy==1.18.1 text2num==3.1.0
sha256sum --check gates/speech-model.sha256
.build/venv/bin/python -m unittest tools.speech_tests
.build/venv/bin/python -m tools.nitro_synthetic
```

Use the generated directory as an argument to .build/venv/bin/python -m tools.speech_report. The default generator uses system eSpeak NG. The optional --piper generator requires piper-tts 1.9.2 and a local Lessac medium ONNX model and JSON under .cache/vits-piper-en_US-lessac-medium. Keep the voice, generated files and test tools local pending rights review. These test engines are independent of product voice output.

The editor asks for capture only when the microphone button is pressed. Browser AudioContext resamples to 16 kHz. AudioWorklet emits 100 ms frames. The button finishes the utterance. Input ends on a one-second pause after speech or a 60-second cap. A spoken stop aborts the active request and restores the draft. The user reviews the transcription and submits it with Build. This is a single-utterance workflow. Continuous corrective modeling is still pending. No microphone access occurs during synthetic tests.

## Reuse and limitations

Reviewed Freefall 67d375713405aab12cea4bc5eadab121d822af71 audio/early.py and decide/local.py. Preserve provisional text through short pauses and route stop locally. Use sherpa-onnx CPU transducer streaming following the online-decode-files.py API at 5e66ba3db9e93f1b76a7ae748f15e343ecbb6786. English text2num 3.1.0 normalizes decimals and common metric and inch units. Coordinates must have one unique numeric grouping. A diagnostic flag prevents Build on unresolved triples.

The separate recognition probes compare FFmpeg PocketSphinx, whisper.cpp c331e9ca30b539cb5104150cabd654b6d6cd011c tiny.en and sherpa-onnx. Whole-file transcription is a baseline only. A paced comparison against pause-triggered transcription, real microphone tests and consented speech remain required. English name errors, missing decimals and missing units prevent automatic commits. Keep all original gate criteria. M15 cannot advance.

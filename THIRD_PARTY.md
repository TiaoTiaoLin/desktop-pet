# Third-party software and models

Mochi's own code is under the [MIT License](LICENSE). The installer does not include any AI models or the dictionary. When you choose to download them, Mochi fetches each file from its original publisher, checks it against a known SHA-256 hash, and keeps it in `%APPDATA%\com.desktoppet.app`. Each one stays under its own license:

| Part | What | Source | License |
|---|---|---|---|
| Chat | llama.cpp server, build b13097 (CUDA on NVIDIA cards, Vulkan on others) | [ggml-org/llama.cpp](https://github.com/ggml-org/llama.cpp) | MIT |
| Chat | CUDA runtime DLLs shipped with llama.cpp (NVIDIA cards only) | [NVIDIA](https://docs.nvidia.com/cuda/eula/) | NVIDIA CUDA EULA |
| Chat | Qwen3.5-4B by Qwen (Q4_K_M + vision projector, GGUF conversion by Unsloth) | [Qwen/Qwen3.5-4B](https://huggingface.co/Qwen/Qwen3.5-4B), files from [unsloth/Qwen3.5-4B-GGUF](https://huggingface.co/unsloth/Qwen3.5-4B-GGUF) | Apache-2.0 |
| Voice | Silero VAD | [snakers4/silero-vad](https://github.com/snakers4/silero-vad) | MIT |
| Voice | SenseVoice Small (speech recognition) | [FunAudioLLM/SenseVoice](https://github.com/FunAudioLLM/SenseVoice) | FunASR model license, see its repository |
| Voice | Kokoro multi-lang v1.1 (Mochi's voice) | [hexgrad/Kokoro-82M](https://huggingface.co/hexgrad/Kokoro-82M) | Apache-2.0 |
| Hi Mochi | Zipformer keyword spotter, zh-en | [k2-fsa/sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx) | Apache-2.0 |
| Dictionary | ECDICT English–Chinese dictionary | [skywind3000/ECDICT](https://github.com/skywind3000/ECDICT) | MIT |
| Dictionary | Open English WordNet, 2026 edition | [globalwordnet/english-wordnet](https://github.com/globalwordnet/english-wordnet) ([en-word.net](https://en-word.net/)) | CC BY 4.0 |

The voice and wake-word models are the ONNX conversions published by [sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx/releases).

After downloading the dictionary, Mochi converts ECDICT and Open English WordNet into one local database (`dict\dictionary.sqlite`) for lookups and quizzes, keeping a subset of their fields and changing nothing else. Open English WordNet is based on Princeton WordNet 3.0, whose license asks that this notice be kept: *WordNet 3.0 Copyright 2006 by Princeton University. All rights reserved.* See the [WordNet license](https://wordnet.princeton.edu/license-and-commercial-use).

## Built into Mochi

- [Tauri](https://tauri.app/): MIT or Apache-2.0
- [sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx) and [ONNX Runtime](https://github.com/microsoft/onnxruntime): Apache-2.0 and MIT
- [React](https://react.dev/): MIT
- Weather, when you turn it on, comes from [Open-Meteo](https://open-meteo.com/) (CC BY 4.0).
- The other Rust crates and npm packages are listed in `src-tauri/Cargo.lock` and `package-lock.json`. Nearly all are MIT or Apache-2.0.

## Fredoka

Mochi's lettering is [Fredoka](https://github.com/hafontia/Fredoka-One), under the SIL Open Font License 1.1.

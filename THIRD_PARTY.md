# Third-party software and models

Mochi's own code is under the [MIT License](LICENSE). The installer does not include any AI models. When you choose to download them, Mochi fetches each file from its original publisher, checks it against a known SHA-256 hash, and keeps it in `%APPDATA%\com.desktoppet.app`. Each one stays under its own license:

| Part | What | Source | License |
|---|---|---|---|
| Chat | llama.cpp server, build b13097 (CUDA) | [ggml-org/llama.cpp](https://github.com/ggml-org/llama.cpp) | MIT |
| Chat | CUDA runtime DLLs shipped with llama.cpp | [NVIDIA](https://docs.nvidia.com/cuda/eula/) | NVIDIA CUDA EULA |
| Chat | Qwen3-VL-4B-Instruct (Q4_K_M + vision projector) | [Qwen/Qwen3-VL-4B-Instruct-GGUF](https://huggingface.co/Qwen/Qwen3-VL-4B-Instruct-GGUF) | Apache-2.0 |
| Voice | Silero VAD | [snakers4/silero-vad](https://github.com/snakers4/silero-vad) | MIT |
| Voice | SenseVoice Small (speech recognition) | [FunAudioLLM/SenseVoice](https://github.com/FunAudioLLM/SenseVoice) | FunASR model license, see its repository |
| Voice | Kokoro multi-lang v1.1 (Mochi's voice) | [hexgrad/Kokoro-82M](https://huggingface.co/hexgrad/Kokoro-82M) | Apache-2.0 |
| Hi Mochi | Zipformer keyword spotter, zh-en | [k2-fsa/sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx) | Apache-2.0 |

The voice and wake-word models are the ONNX conversions published by [sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx/releases).

## Built into Mochi

- [Tauri](https://tauri.app/): MIT or Apache-2.0
- [sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx) and [ONNX Runtime](https://github.com/microsoft/onnxruntime): Apache-2.0 and MIT
- [React](https://react.dev/): MIT
- Weather, when you turn it on, comes from [Open-Meteo](https://open-meteo.com/) (CC BY 4.0).
- The other Rust crates and npm packages are listed in `src-tauri/Cargo.lock` and `package-lock.json`. Nearly all are MIT or Apache-2.0.

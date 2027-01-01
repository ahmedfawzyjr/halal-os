#!/bin/bash
# Builds whisper.cpp and the multilingual "base" speech model into a folder, so that Amina hears offline.
# Usage: build_speech.sh <folder>
set -euo pipefail
OUT="$(mkdir -p "$1" && cd "$1" && pwd)"
COMMIT=f24588a272ae8e23280d9c220536437164e6ed28 # v1.8.5
SOURCE_SHA256=c3488eba0c6666a8b256f53267c129aa46292b35b0cb7391e4b5623cf9e23c8d
MODEL_SHA1=465707469ff3a37a2b9b8d8f89f2f99de7299dac # from models/README.md of that commit
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT
cd "$WORK"
curl -fsSL --retry 3 "https://codeload.github.com/ggml-org/whisper.cpp/tar.gz/$COMMIT" -o source.tgz
echo "$SOURCE_SHA256  source.tgz" | sha256sum -c -
tar xzf source.tgz --strip-components=1
# One library per kind of processor, chosen when it starts: old and new computers both work
cmake -B build -DCMAKE_BUILD_TYPE=Release -DBUILD_SHARED_LIBS=ON -DGGML_NATIVE=OFF -DGGML_BACKEND_DL=ON \
    -DGGML_CPU_ALL_VARIANTS=ON -DGGML_OPENMP=OFF -DWHISPER_BUILD_TESTS=OFF -DWHISPER_BUILD_SERVER=OFF \
    -DCMAKE_BUILD_WITH_INSTALL_RPATH=ON '-DCMAKE_INSTALL_RPATH=$ORIGIN' > cmake.log
cmake --build build -j"$(nproc)" > make.log || { tail -n 40 make.log; exit 1; }
cp build/bin/whisper-cli LICENSE "$OUT/"
find build \( -name 'libggml-cpu-*.so' -o -name '*.so.[0-9]' \) -exec cp -L {} "$OUT/" \;
strip "$OUT"/whisper-cli "$OUT"/*.so*
curl -fsSL --retry 3 https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-base.bin -o base.bin
echo "$MODEL_SHA1  base.bin" | sha1sum -c -
LD_LIBRARY_PATH="$OUT" build/bin/whisper-quantize base.bin "$OUT/ggml-base-q5_1.bin" q5_1 > /dev/null
ls -l "$OUT"

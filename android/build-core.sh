#!/usr/bin/env bash
# Compila o núcleo em Rust para Android e gera os bindings Kotlin.
# Uso: build-core.sh <pasta jniLibs> <pasta kotlin> [abi...]     (o Gradle chama sozinho)
set -euo pipefail

jni_out=$(realpath -m "$1"); kotlin_out=$(realpath -m "$2"); shift 2
abis=("$@"); [ ${#abis[@]} -gt 0 ] || abis=(arm64-v8a x86_64)
api=26 # igual ao minSdk

cd "$(dirname "$0")/.."
sdk=${ANDROID_HOME:-$HOME/Android/Sdk}
ndk=${ANDROID_NDK_HOME:-$(ls -d "$sdk"/ndk/* | sort -V | tail -1)}
bin=$(ls -d "$ndk"/toolchains/llvm/prebuilt/*/bin | head -1)
target_dir=${CARGO_TARGET_DIR:-$PWD/target}
cargo=$(command -v cargo || echo "$HOME/.cargo/bin/cargo")

for abi in "${abis[@]}"; do
  case $abi in
    arm64-v8a)   triple=aarch64-linux-android;    clang=aarch64-linux-android$api-clang ;;
    armeabi-v7a) triple=armv7-linux-androideabi;  clang=armv7a-linux-androideabi$api-clang ;;
    x86_64)      triple=x86_64-linux-android;     clang=x86_64-linux-android$api-clang ;;
    x86)         triple=i686-linux-android;       clang=i686-linux-android$api-clang ;;
    *) echo "ABI desconhecida: $abi" >&2; exit 1 ;;
  esac
  env_triple=${triple//-/_}
  export "CC_$env_triple=$bin/$clang" "AR_$env_triple=$bin/llvm-ar"
  export "CARGO_TARGET_${env_triple^^}_LINKER=$bin/$clang"
  # Aparelhos novos usam páginas de memória de 16 KB.
  export "CARGO_TARGET_${env_triple^^}_RUSTFLAGS=-C link-arg=-Wl,-z,max-page-size=16384"
  "$cargo" build -p syno-ffi --lib --profile android --target "$triple"
  mkdir -p "$jni_out/$abi"
  cp "$target_dir/$triple/android/libsyno_ffi.so" "$jni_out/$abi/"
done

# Os bindings são iguais para todas as ABIs.
"$cargo" run -q -p syno-ffi --features bindgen --bin uniffi-bindgen -- \
  generate "$target_dir/$triple/android/libsyno_ffi.so" \
  --language kotlin --no-format --out-dir "$kotlin_out"

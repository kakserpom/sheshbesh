#!/usr/bin/env bash
# Production-сборка leptos-GUI (sheshbesh-gui) под минимальный размер.
#
# 1) trunk build --cargo-profile wasm — LTO + opt-level="z" + panic="abort"
#    + strip (тот же [profile.wasm], что у AI-воркера в build-worker.sh).
#    Заодно чинит давний баг: раньше beforeBuildCommand звал `trunk build` без
#    --release/--cargo-profile, и Tauri тащил в прод 37.6 MB debug-wasm.
# 2) wasm-opt -Oz поверх wasm-bindgen-вывода. Набор --enable-* идентичен
#    build-worker.sh: rustc не эмитит target-features-секцию для wasm32, поэтому
#    binaryen сам не угадывает нужные фичи — включаем вручную то, что код реально
#    использует (bulk-memory для memory.fill/copy, nontrapping-float-to-int для
#    trunc_sat, mutable-globals/sign-ext/reference-types/multivalue — baseline
#    для современных браузеров). Не трогает server/TUI/Tauri-native release —
#    те собираются обычным `cargo build --release` без этого target.
set -euo pipefail
cd "$(dirname "$0")"

TRUNK=${TRUNK:-trunk}
WASM_OPT=${WASM_OPT:-wasm-opt}

"$TRUNK" build --cargo-profile wasm

WASM_FILE=$(ls dist/*_bg.wasm)

if command -v "$WASM_OPT" >/dev/null 2>&1; then
    "$WASM_OPT" -Oz \
        --enable-bulk-memory \
        --enable-nontrapping-float-to-int \
        --enable-mutable-globals \
        --enable-sign-ext \
        --enable-reference-types \
        --enable-multivalue \
        "$WASM_FILE" -o "$WASM_FILE"
    SIZE=$(wc -c < "$WASM_FILE" | tr -d ' ')
    echo "[build-prod] wasm-opt -Oz applied -> $WASM_FILE ($SIZE bytes)"
else
    echo "[build-prod] WARNING: wasm-opt not found; skipping binaryen pass" >&2
fi

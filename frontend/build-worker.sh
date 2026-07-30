#!/usr/bin/env bash
set -euo pipefail
SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
WASM_PACK=${WASM_PACK:-wasm-pack}
WASM_OPT=${WASM_OPT:-wasm-opt}
OUT_DIR="$SCRIPT_DIR/public/worker"
OUT_NAME=sheshbesh_ai_worker
WASM_FILE="$OUT_DIR/${OUT_NAME}_bg.wasm"

# Сборка в профиль [profile.wasm] (opt-level="z", LTO, panic="abort", strip).
# --no-opt отключает встроенный wasm-pack-овский wasm-opt, чтобы запустить свой
# с флагом -Oz (максимальное сжатие) поверх уже сжатого профилем бинарника.
"$WASM_PACK" build "$SCRIPT_DIR/ai-worker" \
    --target no-modules \
    --out-dir "$OUT_DIR" \
    --out-name "$OUT_NAME" \
    --profile wasm \
    --no-opt

if command -v "$WASM_OPT" >/dev/null 2>&1; then
    # rustc wasm32 не эмитит target-features-секцию, поэтому binaryen сам не
    # определяет нужные фичи — включаем вручную те, что код использует
    # (bulk-memory для memory.fill/copy, nontrapping-float-to-int для trunc_sat,
    # mutable-globals/sign-ext — стандарт для современных браузеров).
    "$WASM_OPT" -Oz \
        --enable-bulk-memory \
        --enable-nontrapping-float-to-int \
        --enable-mutable-globals \
        --enable-sign-ext \
        --enable-reference-types \
        --enable-multivalue \
        "$WASM_FILE" -o "$WASM_FILE"
    echo "[build-worker] wasm-opt -Oz applied"
else
    echo "[build-worker] WARNING: wasm-opt not found; skipping binaryen pass" >&2
fi

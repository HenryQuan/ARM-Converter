#!/bin/bash
# Generate UniFFI bindings for Swift and Kotlin
# Requires: uniffi-bindgen (install: cargo install uniffi --version 0.32 --features cli)

set -e
cd "$(dirname "$0")/.."

echo "Building release library..."
cargo build --release

mkdir -p bindings/swift bindings/kotlin

echo "Generating Swift bindings..."
uniffi-bindgen generate target/release/arm_enc.dll \
  --language swift --out-dir bindings/swift --no-format

echo "Generating Kotlin bindings..."
uniffi-bindgen generate target/release/arm_enc.dll \
  --language kotlin --out-dir bindings/kotlin --no-format

echo ""
echo "Done! Generated files:"
find bindings -type f -not -path "bindings/generate.sh" | sort

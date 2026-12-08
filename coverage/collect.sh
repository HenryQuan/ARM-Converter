#!/usr/bin/env bash
# Build a corpus of real compiler output and dump it as one instruction per line.
#
#   ./coverage/collect.sh
#
# Needs clang with the aarch64/armv7 backends and the GNU objdump binaries that
# already live in python/arm_converter/tools.
set -euo pipefail

cd "$(dirname "$0")/.."
ROOT="$PWD"
TOOLS="$ROOT/python/arm_converter/tools"
OUT="$ROOT/coverage/corpus.txt"
TMP="${TMPDIR:-/tmp}/arm-cov-corpus"
rm -rf "$TMP"; mkdir -p "$TMP"

CLANG="${CLANG:-clang}"
A64_OBJDUMP="$TOOLS/aarch64-none-elf-objdump.exe"
A32_OBJDUMP="$TOOLS/arm-none-eabi-objdump.exe"

opts=(-O0 -O1 -O2 -O3 -Os)

for src in coverage/src/*.c; do
    name="$(basename "$src" .c)"
    for opt in "${opts[@]}"; do
        "$CLANG" --target=aarch64-none-elf -march=armv8-a+simd -ffreestanding -nostdlib \
            "$opt" -c "$src" -o "$TMP/a64-$name$opt.o" 2>/dev/null || true
        "$CLANG" --target=armv7-none-eabi -march=armv7-a -mfpu=neon -mfloat-abi=softfp -ffreestanding -nostdlib \
            "$opt" -c "$src" -o "$TMP/a32-$name$opt.o" 2>/dev/null || true
    done
done

: > "$TMP/raw-a64.txt"
: > "$TMP/raw-a32.txt"
for obj in "$TMP"/*.o; do
    case "$(basename "$obj")" in
        a64-*) "$A64_OBJDUMP" -d "$obj" >> "$TMP/raw-a64.txt" || true ;;
        a32-*) "$A32_OBJDUMP" -d "$obj" >> "$TMP/raw-a32.txt" || true ;;
    esac
done

# Strip "  0:\t52800068 \t", trailing comments, and assembler-only suffixes.
norm() {
    sed -E \
        -e 's/^[[:space:]]*[0-9a-fA-F]+:[[:space:]]*[0-9a-fA-F]{8}[[:space:]]+//' \
        -e 's/[[:space:]]*\/\/.*$//' \
        -e 's/[[:space:]]*;.*$//' \
        -e 's/[[:space:]]*@.*$//' \
        -e 's/^([a-z0-9]+)\.(n|w)([[:space:]]|$)/\1\3/' \
        "$1" \
      | sed -E -e 's/[[:space:]]+/ /g' -e 's/^ //' -e 's/ $//' \
      | grep -E '^[a-z]' \
      | grep -viE '^(\.|undefined|udf|svc|bkpt|hlt|brk|dc |ic |at |tlbi |sys )'
}

{
    norm "$TMP/raw-a64.txt" | sed 's/^/a64\t/'
    norm "$TMP/raw-a32.txt" | sed 's/^/a32\t/'
} > "$OUT"

total=$(grep -c . "$OUT")
uniq=$(cut -f2- "$OUT" | sort -u | wc -l)
echo "wrote $OUT"
echo "lines: $total   unique instructions: $uniq"

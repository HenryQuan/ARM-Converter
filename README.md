# ARM Converter

A local ARM converter for iOS/macOS Reverse Engineering. Converts ARM32 & ARM64 assembly to machine code — **no external tools, no prebuilt binaries**.

Before: Python script + 4 bundled EXEs (~10 MB, Windows-only)  
After: Single Rust binary (179 KB, **any platform**)

## Quick Start

```bash
# Build
cargo build --release

# Use
echo "mov x0, x1" | ./target/release/arm-enc
echo "add x0, x1, #42" | ./target/release/arm-enc
arm-enc < instructions.txt
```

## Supported Instructions

| ARM64                      | ARM32                      |
|----------------------------|----------------------------|
| add, sub, cmp, adds, subs  | add, sub, cmp              |
| mov (reg + immediate)      | mov (reg + immediate)      |
| ldr, str (immediate)       | ldr, str (immediate)       |
| ldp, stp (offset)          | —                          |
| b, bl                      | b, bl                      |
| ret, nop                   | bx, nop                    |

## Output Format

```
d503201f:	nop
8a0103e0:	mov	x0, x1
9100a820:	add	x0, x1, #42
```

## Cross-Platform

Compiles everywhere Rust compiles:

| Platform | Command |
|----------|---------|
| Linux/Mac | `cargo build --release` |
| Windows   | `cargo build --release` |
| Web (WASM) | `cargo build --target wasm32-unknown-unknown` |
| iOS/Android | Via Rust cross-compilation targets |

## How It Works

Direct instruction encoding using ARM Architecture Reference Manual bit layouts — no assembler, no external dependency.

## License

AGPL-3.0 (inherited from original project)

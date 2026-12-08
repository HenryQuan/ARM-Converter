# ARM Converter

Self-contained **ARM32 & ARM64** assembly to machine code encoder.
No assembler, no objdump, no LLVM.

```bash
echo "mov x0, x1" | arm-enc    # ARM64 -> E00301AA
echo "add r0, r1, r2" | arm-enc # ARM32 -> 020081E0
```

The same Rust core runs on the command line, in the browser (WASM), and in
native apps (Swift, Kotlin, Java, C#, Python) through [BoltFFI](https://boltffi.dev).

## Layout

```
core/       Rust encoder/decoder, CLI, C FFI, BoltFFI bindings
frontend/   Web UI (Bun + Vite + WASM)
python/     Legacy Python wrapper and bundled GNU tools
```

One core, one frontend. Everything else lives inside one of them.

## CLI

```bash
cd core
cargo build --release
./target/release/arm-enc --help

# pipe or file input
echo "ldp x0, x1, [x2]" | ./target/release/arm-enc
./target/release/arm-enc < instructions.txt
```

Auto-detects architecture from register names: **R registers** -> ARM32,
**X/W registers** -> ARM64.

## Supported Instructions

| ARM64 | ARM32 |
|-------|-------|
| add, sub, cmp, adds, subs, mov, neg | add, adds, sub, subs, cmp, mov |
| movz, movn, movk | |
| and, orr, eor, ands, bic | and, orr, eor, bic, ands |
| ldr, str, ldrb, strb, ldur, stur | ldr, str, ldrb, strb |
| ldp, stp | ldrh, strh |
| lsl, lsr, asr, ror (imm and register) | lsl, lsr, asr |
| sxtb, sxth, uxtb, uxth | mvn, rsb, tst |
| csel, csinc, csinv, csneg, cinc, cset | push, pop |
| sbfiz, ubfiz, sbfx, ubfx, extr | mul, bx |
| mrs, msr | b, bl |
| b, bl, ret, nop, adr | nop |
| dmb, dsb, isb | dmb, dsb, isb |
| mul, madd, msub, mneg | |
| Pre/post-indexed LDR/STR (`[x1, #8]!`, `[x1], #8`) | |

ARM32 also takes the `fp`, `ip`, `sl` and `sb` register aliases.

Add and subtract take shifted or extended operands, like
`add x0, x1, x2, lsl #3` and `add x0, x1, w2, sxtw #2`.

About 70 instruction types, verified against GNU as (`aarch64-none-elf` / `arm-none-eabi`).

## Web UI

The site is a small Vite app. It calls the Rust encoder compiled to WASM, so
everything runs in the browser with no server.

Both panes are editable. Edit the assembly on the left and the hex fills in on
the right. Edit the hex on the right and the assembly fills in on the left.

```bash
# from the repo root
bun install
cd frontend && bun install && cd ..
bun run dev
```

Open http://localhost:5173.

`bun run dev` runs `boltffi pack wasm` first, copies the generated package into
`frontend/src/wasm`, then starts Vite. To rebuild only the site:

```bash
bun run build   # static output in frontend/dist
```

## Deploy

The site runs on Cloudflare Workers static assets at https://arm.tragichero.win.

```bash
bun run deploy
```

That builds the WASM and the frontend, then runs `wrangler deploy`. The first
time, log in with `bunx wrangler login`. The custom domain and the asset folder
live in `wrangler.jsonc`, so the DNS record is created on the first deploy.

For CI, set `CLOUDFLARE_API_TOKEN` and `CLOUDFLARE_ACCOUNT_ID` instead of
logging in.

## Bindings (BoltFFI)

BoltFFI replaces the old UniFFI setup. It generates bindings for Swift, Kotlin,
Java, C#, TypeScript/WASM, and Python from the same exported functions.

```bash
cargo install boltffi_cli
cd core

boltffi pack wasm      # dist/wasm - WASM + TypeScript + npm package
boltffi pack apple     # dist/apple - XCFramework + SwiftPM package
boltffi pack android   # dist/android - jniLibs + Kotlin
boltffi pack java      # dist/java
boltffi pack csharp    # dist/csharp
boltffi pack python    # dist/python
```

The exported API in `core/src/lib.rs`:

```rust
#[export]
pub fn encode_line(input: String) -> String;

#[export]
pub fn encode(input: String) -> String;

#[export]
pub fn decode_line(input: String) -> String;

#[export]
pub fn decode(input: String) -> String;
```

TypeScript usage from the generated package:

```typescript
import { encodeLine, decodeLine } from "arm-enc";

encodeLine("mov x0, x1"); // "E00301AA:\tmov\tx0, x1"
decodeLine("E00301AA");   // "mov x0, x1"
```

Swift and Kotlin follow the same names once packed.

## C FFI

The shared library still exports plain C functions for any language.

```c
char* arm_enc_encode(const char* input);   // encode, returns malloc'd string
void  arm_enc_free_string(char* s);         // free the returned string
char* arm_enc_version();                    // version string
```

### Python (ctypes)

```python
import ctypes
lib = ctypes.CDLL("./core/target/release/arm_enc.dll")  # or .so / .dylib
lib.arm_enc_encode.restype = ctypes.c_char_p

result = lib.arm_enc_encode(b"mov x0, x1\nadd r0, r1, r2")
print(result.decode())
lib.arm_enc_free_string(result)
```

## How It Works

Direct instruction encoding from the ARM Architecture Reference Manual bit
layouts. The library has no external dependencies at runtime and builds
wherever Rust builds: Windows, Linux, macOS, iOS, Android, WASM.

## Test

```bash
cd core
cargo test
```

`tests/compare_with_gnu_as.rs` checks the encoder against GNU as. It uses the
bundled binaries in `python/arm_converter/tools`.

`tests/coverage.rs` measures how much real compiler output the encoder covers.
See `coverage/README.md` for the corpus and the numbers.

## License

AGPL-3.0

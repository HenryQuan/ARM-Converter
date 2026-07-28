# ARM Encoder

Self-contained **ARM32 & ARM64** assembly → machine code encoder.  
**No external tools needed** — no assembler, no objdump, no LLVM.

```bash
echo "mov x0, x1" | arm-enc    # ARM64 → e00301aa
echo "add r0, r1, r2" | arm-enc # ARM32 → 020081e0
```

## Usage

```bash
# Pipe a single instruction
echo "ldp x0, x1, [x2]" | arm-enc

# File input
arm-enc < instructions.txt

# Mixed ARM32/ARM64 (auto-detected from register names)
echo -e "mov r0, r1\nmov x0, x1" | arm-enc
```

Auto-detects architecture: **R registers** → ARM32, **X/W registers** → ARM64.

## Supported Instructions

| ARM64 | ARM32 |
|-------|-------|
| add, sub, cmp, adds, subs, mov | add, sub, cmp, mov |
| and, orr, eor, ands, bic | and, orr, eor, bic, ands |
| ldr, str, ldrb, strb, ldur, stur | ldr, str, ldrb, strb |
| ldp, stp | ldrh, strh |
| lsl, lsr, asr | lsl, lsr, asr |
| sxtb, sxth, uxtb, uxth | mvn, rsb, tst |
| csel, csinc, csinv, csneg, cinc, cset | push, pop |
| sbfiz, ubfiz, sbfx, ubfx, extr | mul, bx |
| mrs, msr | b, bl |
| b, bl, ret, nop, adr | nop |
| Pre/post-indexed LDR/STR (`[x1, #8]!`, `[x1], #8`) | |

**~60 instruction types**, all verified against GNU as (aarch64-none-elf / arm-none-eabi).

## Build

```bash
cargo build --release
./target/release/arm-enc --help
```

## WASM (Browser / Node.js)

### Build

```bash
# Install wasm-bindgen CLI (once)
cargo install wasm-bindgen-cli

# Build for WASM
rustup target add wasm32-unknown-unknown
cargo build --release --features wasm --target wasm32-unknown-unknown

# Generate JS bindings
wasm-bindgen target/wasm32-unknown-unknown/release/arm_enc.wasm \
  --out-dir js --target web
```

### Use

```javascript
import { encode_line, encode } from './js/arm_enc.js';

// Single instruction
console.log(encode_line("mov x0, x1"));
// → "e00301aa:\tmov\tx0, x1"

// Multiple instructions
console.log(encode("ldr x0, [x1, #8]\nadd r0, r1, r2"));
// → "2004f0e9:\tldr\tx0, [x1, #8]\n020081e0:\tadd\tr0, r1, r2"
```

TypeScript definitions are included at `js/arm_enc.d.ts`.

See `js/arm_enc.js` for the JS wrapper API.

## C FFI (Python, Ruby, Go, Zig, C, …)

The DLL/SO exposes plain C functions. No extra tooling needed — just link and call.

```c
char* arm_enc_encode(const char* input);   // encode, returns malloc'd string
void  arm_enc_free_string(char* s);         // free the returned string
char* arm_enc_version();                    // version string
```

### Python (ctypes)

```python
import ctypes
lib = ctypes.CDLL("./target/release/arm_enc.dll")  # or .so / .dylib
lib.arm_enc_encode.restype = ctypes.c_char_p

result = lib.arm_enc_encode(b"mov x0, x1\nadd r0, r1, r2")
print(result.decode())
# e00301aa:	mov	x0, x1
# 020081e0:	add	r0, r1, r2

lib.arm_enc_free_string(result)
```

### Ruby (FFI)

```ruby
require 'ffi'
module ArmEnc
  extend FFI::Library
  ffi_lib './target/release/libarm_enc.so'
  attach_function :arm_enc_encode, [:string], :string
  attach_function :arm_enc_free_string, [:pointer], :void
end
puts ArmEnc.arm_enc_encode("mov x0, x1")
```

### Go (cgo)

```go
/*
#cgo LDFLAGS: -L./target/release -larm_enc
#include <stdlib.h>
char* arm_enc_encode(const char* input);
void arm_enc_free_string(char* s);
*/
import "C"
import "unsafe"

func encode(asm string) string {
    cStr := C.arm_enc_encode(C.CString(asm))
    defer C.arm_enc_free_string(cStr)
    return C.GoString(cStr)
}
```

## Cross-Platform Native Bindings (iOS/Android via UniFFI)

Call the encoder natively from **Swift** or **Kotlin**.

```bash
cargo install uniffi --version 0.32 --features cli
./bindings/generate.sh
```

**Swift** (iOS/macOS):
```swift
import arm_enc
let result = arm_enc.encodeLine(input: "mov x0, x1")
// → "e00301aa:\tmov\tx0, x1"
```

**Kotlin** (Android):
```kotlin
import uniffi.arm_enc.*
val result = arm_enc.`encodeLine`("mov x0, x1")
// → "e00301aa:\tmov\tx0, x1"
```

See [bindings/README.md](bindings/README.md) for full details.

## How It Works

Direct instruction encoding from the ARM Architecture Reference Manual bit layouts — no external assembler. Runs anywhere Rust compiles: **Windows, Linux, macOS, iOS, Android, WASM**.

## Project Structure

```
src/
  main.rs     — CLI entry point
  lib.rs      — Library + UniFFI + C FFI + WASM public API
  parser.rs   — Tokenizer, register/immediate parsing
  arm64.rs    — ARM64 encoder (~60 instruction types)
  arm32.rs    — ARM32 encoder (~25 instruction types)
  error.rs    — Error type
tests/
  compare_with_gnu_as.rs — 64 tests verified against GNU as
js/
  arm_enc.js      — JS wrapper + API contract
  arm_enc.d.ts    — TypeScript definitions
bindings/
  swift/      — Generated Swift bindings (iOS/macOS)
  kotlin/     — Generated Kotlin bindings (Android)
  generate.sh — Script to regenerate UniFFI bindings
```

## License

AGPL-3.0

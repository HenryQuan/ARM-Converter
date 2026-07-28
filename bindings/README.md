# UniFFI Bindings

Native bindings for [arm-enc](..) — call the ARM encoder directly from **Swift** (iOS/macOS) or **Kotlin** (Android).

## Generate

```bash
# Install uniffi-bindgen (once)
cargo install uniffi --version 0.32 --features cli

# Generate bindings
./bindings/generate.sh
```

Output:
```
bindings/swift/arm_enc.swift
bindings/swift/arm_encFFI.h
bindings/swift/arm_encFFI.modulemap
bindings/kotlin/uniffi/arm_enc/arm_enc.kt
```

## Swift Usage

```swift
import arm_enc

// Encode a single instruction
let result = arm_enc.encodeLine(input: "mov x0, x1")
print(result) // "e00301aa:\tmov\tx0, x1"

// Encode multiple lines
let all = arm_enc.encode(input: "mov x0, x1\nadd r0, r1, r2")
print(all)
```

### Xcode Integration

1. Add `arm_enc.dll` (or `.dylib`/`.so`) to your project
2. Add the generated Swift files
3. Add `arm_encFFI.modulemap` to your Swift import paths

## Kotlin Usage

```kotlin
import uniffi.arm_enc.*

// Encode a single instruction
val result = arm_enc.`encodeLine`("mov x0, x1")
println(result) // "e00301aa:\tmov\tx0, x1"

// Encode multiple lines
val all = arm_enc.`encode`("mov x0, x1\nadd r0, r1, r2")
println(all)
```

### Android Integration

1. Add the `.so`/`.dll` to your JNI libs
2. Add `arm_enc.kt` to your source

## API

```rust
// Auto-detects ARM64 (X/W regs) vs ARM32 (R regs)
fn encode(input: String) -> String     // multi-line
fn encodeLine(input: String) -> String // single instruction
```

Returns tab-separated output: `hex_code:\tmnemonic\toperands`

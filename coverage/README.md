# Coverage

I did not want a hand-written list of instructions. So the corpus is real
compiler output.

`collect.sh` compiles the small C files in `src/` for AArch64 and ARMv7. It uses
clang at -O0, -O1, -O2, -O3 and -Os. Then it disassembles the object files with
the GNU objdump in `python/arm_converter/tools`. Each line goes into
`corpus.txt` with an `a64` or `a32` tag.

Run it again after adding an instruction:

```bash
bash coverage/collect.sh
```

Then read the report:

```bash
cd core
cargo test --test coverage -- --nocapture
```

The test encodes each line, decodes the result, and encodes it again. A line
only counts if it comes back to the same word. Lines with a symbolic branch
target, like `b 284 <foo+0x28>`, are counted on their own. A label needs to be
resolved first before there is an offset to encode.

## What it says now

| | |
|---|---|
| compiler lines that encode | 6,651 of 8,364 (79.5%) |
| AArch64 | 3,219 of 4,099 (78.5%) |
| ARMv7 | 3,432 of 4,265 (80.5%) |
| unique instruction forms | 1,050 of 1,590 (66.0%) |
| roundtrip of encoded lines | 6,651 of 6,651 (100%) |

About three quarters of the misses are SIMD and floating point. ARM32
condition suffixes (`movne`, `addeq`, `blt`) encode now; the 24 that still
fail are `movw<cond>`, which needs the wide-immediate form first.

It is not 99%. Not close yet. SIMD and floating point is the big one, and that
will take a while.

## Line coverage

```bash
cd core
cargo llvm-cov --summary-only
```

Last run was 87.6% of lines overall. The encoder, decoder and parser sit between
88% and 95%. The total is lower because `main.rs` and the FFI wrappers in
`lib.rs` are not tested.

The coverage test reports the number and does not fail the build. I did not want
a moving number to block a small change.

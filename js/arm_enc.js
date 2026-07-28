/**
 * arm-enc — ARM32/ARM64 assembler for JavaScript (WASM).
 *
 * Build:
 *   cargo build --release --features wasm --target wasm32-unknown-unknown
 *   wasm-bindgen target/wasm32-unknown-unknown/release/arm_enc.wasm --out-dir js --target web
 *
 * Usage:
 *   import { encode, encodeLine } from './js/arm_enc.js';
 *   console.log(encodeLine("mov x0, x1"));
 *   // → "e00301aa:\tmov\tx0, x1"
 */

/**
 * Encode a single ARM32 or ARM64 instruction.
 * Auto-detects architecture from register names (R → ARM32, X/W → ARM64).
 *
 * @param {string} input - Single assembly instruction (e.g. "mov x0, x1")
 * @returns {string} Encoded hex + instruction (e.g. "e00301aa:\tmov\tx0, x1")
 */
export function encodeLine(input) {
    // The WASM module exports this directly — this is just a JS wrapper.
    // After wasm-bindgen generates the actual binding, replace this with:
    //   import { encode_line } from './arm_enc_wasm.js';
    //   export { encode_line as encodeLine };
    // For now, this is a placeholder showing the API contract.
    throw new Error(
        "WASM module not yet generated. Run:\n" +
        "  cargo build --release --features wasm --target wasm32-unknown-unknown\n" +
        "  wasm-bindgen target/wasm32-unknown-unknown/release/arm_enc.wasm --out-dir js --target web\n" +
        "Then use the generated 'arm_enc_wasm.js' instead of this shim."
    );
}

/**
 * Encode multiple instructions (one per line).
 *
 * @param {string} input - Multi-line assembly string
 * @returns {string} Newline-separated encoded results
 */
export function encode(input) {
    return input.split('\n')
        .map(line => line.trim())
        .filter(line => line && !line.startsWith('#') && !line.startsWith('.'))
        .map(line => encodeLine(line))
        .join('\n');
}

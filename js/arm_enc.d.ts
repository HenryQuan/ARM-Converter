/**
 * TypeScript definitions for arm-enc WASM module.
 *
 * After building with wasm-bindgen, the generated JS will have matching signatures.
 * Usage:
 *   import { encodeLine, encode } from './arm_enc.js';
 */

/**
 * Encode a single ARM32 or ARM64 instruction.
 * Auto-detects architecture from register names (R → ARM32, X/W → ARM64).
 *
 * @param input - Single assembly instruction (e.g. "mov x0, x1")
 * @returns Encoded hex + instruction (e.g. "e00301aa:\tmov\tx0, x1")
 *
 * @example
 * ```ts
 * encodeLine("mov x0, x1")
 * // → "e00301aa:\tmov\tx0, x1"
 *
 * encodeLine("add r0, r1, r2")
 * // → "020081e0:\tadd\tr0, r1, r2"
 * ```
 */
export function encodeLine(input: string): string;

/**
 * Encode multiple instructions (one per line).
 * Empty lines and comments (# ...) are ignored.
 *
 * @param input - Multi-line assembly string
 * @returns Newline-separated encoded results
 *
 * @example
 * ```ts
 * encode("mov x0, x1\nadd r0, r1, r2")
 * // → "e00301aa:\tmov\tx0, x1\n020081e0:\tadd\tr0, r1, r2"
 * ```
 */
export function encode(input: string): string;

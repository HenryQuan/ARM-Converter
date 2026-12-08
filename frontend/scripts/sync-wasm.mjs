// Copy the boltffi WASM package into src/wasm so Vite can bundle it.
// Run after `boltffi pack wasm` in core/.
import { cpSync, existsSync, rmSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const source = join(here, "..", "..", "core", "dist", "wasm", "pkg");
const target = join(here, "..", "src", "wasm");

if (!existsSync(join(source, "arm_enc_bg.wasm"))) {
    console.error("WASM package not found. Run `boltffi pack wasm` in core/ first.");
    process.exit(1);
}

rmSync(target, { recursive: true, force: true });
cpSync(source, target, { recursive: true });
console.log("Copied WASM package to src/wasm");

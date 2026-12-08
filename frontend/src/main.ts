import init, { decode, encode } from "./wasm/arm_enc.js";
import wasmUrl from "./wasm/arm_enc_bg.wasm?url";
import "./style.css";

const asmBox = document.querySelector<HTMLTextAreaElement>("#asm")!;
const hexBox = document.querySelector<HTMLTextAreaElement>("#hex")!;
const detected = document.querySelector<HTMLSpanElement>("#detected")!;
const copyButton = document.querySelector<HTMLButtonElement>("#copy")!;

let ready = false;

async function boot() {
    const response = await fetch(wasmUrl);
    await init(response);
    ready = true;
}

function detectArchitecture(source: string): string {
    let arm64 = false;
    let arm32 = false;

    for (const line of source.split("\n")) {
        const code = line.replace(/#.*$/, "").trim().toLowerCase();
        if (!code) continue;
        if (/\b[wx]\d+\b|\bsp\b|\blr\b|\bfp\b/.test(code)) arm64 = true;
        if (/\br\d+\b|\bpc\b|\blr\b|\bsp\b/.test(code)) arm32 = true;
    }

    if (arm64 && arm32) return "mixed";
    if (arm64) return "ARM64";
    if (arm32) return "ARM32";
    return "auto-detect";
}

// encode() returns "HEX:\tmnemonic\toperands" per line. The hex pane only
// wants the bytes, so drop everything after the colon.
function toHexText(source: string): string {
    const out = encode(source);
    if (!out) return "";
    return out
        .split("\n")
        .map((line) => {
            if (line.startsWith("error:")) return line;
            const colon = line.indexOf(":");
            return colon >= 0 ? line.slice(0, colon) : line;
        })
        .join("\n");
}

function toAsmText(source: string): string {
    return decode(source);
}

let timer: number | undefined;
function debounce(run: () => void) {
    window.clearTimeout(timer);
    timer = window.setTimeout(run, 60);
}

asmBox.addEventListener("input", () => {
    if (!ready) return;
    debounce(() => {
        hexBox.value = toHexText(asmBox.value);
        detected.textContent = detectArchitecture(asmBox.value);
    });
});

hexBox.addEventListener("input", () => {
    if (!ready) return;
    debounce(() => {
        asmBox.value = toAsmText(hexBox.value);
        detected.textContent = detectArchitecture(asmBox.value);
    });
});

copyButton.addEventListener("click", async () => {
    if (!hexBox.value) return;
    await navigator.clipboard.writeText(hexBox.value);
    copyButton.textContent = "Copied";
    window.setTimeout(() => (copyButton.textContent = "Copy"), 1200);
});

function show(assembly: string) {
    asmBox.value = assembly;
    hexBox.value = toHexText(assembly);
    detected.textContent = detectArchitecture(assembly);
}

for (const button of document.querySelectorAll<HTMLButtonElement>("[data-example]")) {
    button.addEventListener("click", () => {
        show(button.dataset.example ?? "");
        asmBox.focus();
    });
}

boot().then(() => show("mov x0, x1\nadd r0, r1, r2"));

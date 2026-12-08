import init, { encode } from "./wasm/arm_enc.js";
import wasmUrl from "./wasm/arm_enc_bg.wasm?url";
import "./style.css";

const input = document.querySelector<HTMLTextAreaElement>("#input")!;
const output = document.querySelector<HTMLDivElement>("#output")!;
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

function render(source: string) {
    if (!ready) return;

    const trimmed = source.trim();
    if (!trimmed) {
        output.innerHTML = '<p class="empty">Encoded instructions appear here.</p>';
        detected.textContent = "auto-detect";
        return;
    }

    detected.textContent = detectArchitecture(source);

    const lines = encode(source).split("\n").filter(Boolean);

    output.innerHTML = "";
    for (const line of lines) {
        if (line.startsWith("error:")) {
            const row = document.createElement("div");
            row.className = "row error";
            row.textContent = line;
            output.append(row);
            continue;
        }

        const [hex, ...rest] = line.split("\t");
        const row = document.createElement("div");
        row.className = "row";

        const bytes = document.createElement("code");
        bytes.className = "bytes";
        bytes.textContent = hex.replace(/:$/, "");

        const text = document.createElement("span");
        text.className = "text";
        text.textContent = rest.join(" ");

        row.append(bytes, text);
        output.append(row);
    }
}

let timer: number | undefined;
input.addEventListener("input", () => {
    window.clearTimeout(timer);
    timer = window.setTimeout(() => render(input.value), 60);
});

copyButton.addEventListener("click", async () => {
    const text = Array.from(output.querySelectorAll(".row:not(.error) .bytes"))
        .map((node) => node.textContent)
        .join("\n");
    if (!text) return;
    await navigator.clipboard.writeText(text);
    copyButton.textContent = "Copied";
    window.setTimeout(() => (copyButton.textContent = "Copy"), 1200);
});

for (const button of document.querySelectorAll<HTMLButtonElement>("[data-example]")) {
    button.addEventListener("click", () => {
        input.value = button.dataset.example ?? "";
        render(input.value);
        input.focus();
    });
}

input.value = "mov x0, x1\nadd r0, r1, r2";

boot().then(() => render(input.value));

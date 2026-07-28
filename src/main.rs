use std::io::{self, BufRead, Write};
use arm_enc::{parser, arm64, arm32};

fn encode_line(line: &str) -> Option<(u32, String, String)> {
    let line = line.trim();
    if line.is_empty() || line.starts_with('#') || line.starts_with('.') {
        return None;
    }

    let (mnemonic, rest) = line.split_once(|c: char| c.is_whitespace()).unwrap_or((line, ""));
    let operands_str = rest.trim();
    let tokens = parser::tokenize(operands_str);

    let arch_is_arm64 = parser::is_arm64(mnemonic, &tokens);

    let result = if arch_is_arm64 {
        arm64::encode(&mnemonic.to_lowercase(), &tokens)
    } else {
        arm32::encode(&mnemonic.to_lowercase(), &tokens)
    };

    match result {
        Ok(enc) => Some((enc, mnemonic.to_string(), operands_str.to_string())),
        Err(e) => {
            eprintln!("  FAILED: {} {}  ({})", mnemonic, operands_str, e);
            None
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() > 1 && (args[1] == "-h" || args[1] == "--help") {
        println!("arm-enc — self-contained ARM32/ARM64 assembler");
        println!();
        println!("Usage: echo \"add x0, x1, #42\" | arm-enc");
        println!("       arm-enc < instructions.txt");
        println!();
        println!("Supported: add, sub, cmp, mov, ldr, str, ldp, stp, b, bl, ret, nop (ARM64)");
        println!("          add, sub, cmp, mov, ldr, str, b, bl, bx, nop (ARM32)");
        return;
    }

    let stdin = io::stdin();
    for line in stdin.lock().lines() {
        let line = match line {
            Ok(l) => l,
            Err(_) => break,
        };

        if let Some((code, mnemonic, operands)) = encode_line(&line) {
            // Display as little-endian hex bytes (matching Python converter output)
            let bytes: [u8; 4] = code.to_le_bytes();
            println!("{:02x}{:02x}{:02x}{:02x}:\t{}\t{}",
                     bytes[0], bytes[1], bytes[2], bytes[3],
                     mnemonic, operands);
        }
    }

    // Flush stdout
    let _ = io::stdout().flush();
}

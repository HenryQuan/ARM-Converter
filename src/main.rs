use std::io::{self, BufRead};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() > 1 && (args[1] == "-h" || args[1] == "--help") {
        println!("arm-enc — self-contained ARM32/ARM64 assembler");
        println!();
        println!("Usage: echo \"add x0, x1, #42\" | arm-enc");
        println!("       arm-enc < instructions.txt");
        println!();
        println!("Supported ARM64: add, sub, cmp, mov, ldr, str, ldp, stp, b, bl, ret, nop,");
        println!("  and, orr, eor, ands, bic, lsl, lsr, asr, sxtb, sxth, uxtb, uxth,");
        println!("  csel, csinc, csinv, csneg, cinc, cset, sbfiz, ubfiz, sbfx, ubfx, extr,");
        println!("  ldrb, strb, ldur, stur, mrs, msr, adr, adds, subs");
        println!("Supported ARM32: add, sub, cmp, mov, and, orr, eor, bic, ands, mvn, rsb,");
        println!("  tst, lsl, lsr, asr, ldr, str, ldrb, strb, ldrh, strh, push, pop, mul, bx, b, bl");
        println!();
        println!("Auto-detects ARM64 vs ARM32 from register names (x/w vs r).");
        return;
    }

    let stdin = io::stdin();
    let input: String = stdin.lock().lines().filter_map(|l| l.ok()).collect::<Vec<_>>().join("\n");
    let result = arm_enc::encode(input);
    println!("{}", result);
}

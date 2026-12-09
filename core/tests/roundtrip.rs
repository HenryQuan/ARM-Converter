use arm_enc::parser;

const A64: &[&str] = &[
    "nop", "ret", "b #8", "bl #8",
    "mov x0, x1", "mov x0, #42", "mov w0, #42", "movz x0, #1, lsl #16",
    "movn x0, #0", "movk x0, #1, lsl #32",
    "add x0, x1, #42", "add x0, x1, x2", "sub x2, x3, #42",
    "cmp x5, #100", "cmp x5, x6", "adds x0, x1, #1", "subs x0, x1, #1",
    "neg x0, x1",
    "and x0, x1, x2", "orr x0, x1, x2", "eor x0, x1, x2",
    "ands x0, x1, x2", "bic x0, x1, x2",
    "lsl x0, x1, #5", "lsr x0, x1, #5", "asr x0, x1, #5",
    "lsl w0, w1, #5", "lsr w0, w1, #5", "asr w0, w1, #5",
    "sxtb x0, w1", "sxth x0, w1", "uxtb x0, w1", "uxth x0, w1",
    "sbfiz x0, x1, #5, #10", "ubfiz x0, x1, #5, #10",
    "sbfx x0, x1, #3, #10", "ubfx x0, x1, #3, #10",
    "extr x0, x1, x2, #8", "extr w0, w1, w2, #8",
    "csel x0, x1, x2, eq", "csinc x0, x1, x2, eq",
    "csinv x0, x1, x2, eq", "csneg x0, x1, x2, eq",
    "cinc x0, x1, eq", "cset x0, eq",
    "mrs x0, nzcv", "msr nzcv, x0", "msr daif, x1",
    "adr x0, #100",
    "ldr x0, [x1, #8]", "str w0, [x1, #8]", "ldr x0, [x1]",
    "ldrb w0, [x1, #3]", "strb w0, [x1, #3]",
    "ldr x0, [x1, #8]!", "ldr x0, [x1], #8",
    "ldur x0, [x1, #-8]", "stur x0, [x1, #-8]",
    "ldp x0, x1, [x2]", "stp x0, x1, [x2, #16]", "ldp w0, w1, [x2, #8]",
    "mul w8, w8, w9", "mul x0, x1, x2",
    "madd w0, w11, w10, w0", "msub w0, w8, w1, w0", "mneg x0, x1, x2",
    "lsl w0, w8, w9", "lsr x0, x1, x2", "asr w0, w1, w2",
    "ror x0, x1, x2", "ror x0, x1, #5",
    "add x8, x0, w1, sxtw #2", "subs w8, w8, w9, uxtb",
    "add x0, x1, x2, lsl #3",
    "dmb ish", "dsb sy", "isb",
    "mov w8, #0xffffffff", "mov x8, #-1",
];

const A32: &[&str] = &[
    "push {r4, lr}", "pop {r4, pc}",
    "mul r0, r1, r2", "bx lr",
    "add r0, r1, r2", "sub r0, r1, r2", "mov r0, r1", "mvn r0, r1",
    "mov r0, #42", "cmp r0, #42", "and r0, r1, r2", "orr r0, r1, r2",
    "eor r0, r1, r2", "bic r0, r1, r2", "ands r0, r1, r2", "tst r0, r1",
    "rsb r0, r1, #1", "lsl r0, r1, #5", "lsr r0, r1, #5", "asr r0, r1, #5",
    "ldr r0, [r1, #8]", "str r0, [r1, #8]", "ldrb r0, [r1, #3]",
    "strb r0, [r1, #3]", "ldrh r0, [r1, #6]", "strh r0, [r1, #6]",
    "adds r0, r1, r2", "subs r0, r1, #1",
    "push {fp, lr}", "pop {fp, pc}", "mov fp, sp",
    "mov r0, #0xff000000",
    "ldr r0, [r1, #-4]", "str r0, [r1, #-4]", "ldrh r0, [r1, #-2]",
    "add ip, sp, #8",
    "add r0, r0, r1, lsl #2", "orr r0, r0, r1, lsr #24",
    "bic r0, r0, r1, lsl r2", "and r0, r2, r0, lsr r1",
    "dmb ish", "dsb sy", "isb",
    "nop",
    // conditional suffixes
    "movne r0, r1", "addeq r0, r1, #42", "cmpne r0, #1",
    "ldreq r0, [r1, #8]", "strne r0, [r1, #-8]",
    "blt #8", "bne #-4",
    // edge cases: bal is b + al (plain branch, no link); teq must not split
    "bal #8", "teq r0, #1",
];

fn encode_line(line: &str, is64: bool) -> u32 {
    let (mnemonic, rest) = line.split_once(' ').unwrap_or((line, ""));
    let tokens = parser::tokenize(rest);
    if is64 {
        arm_enc::arm64::encode(mnemonic, &tokens).unwrap()
    } else {
        arm_enc::arm32::encode(mnemonic, &tokens).unwrap()
    }
}

fn to_hex(word: u32) -> String {
    let bytes = word.to_le_bytes();
    format!("{:02X}{:02X}{:02X}{:02X}", bytes[0], bytes[1], bytes[2], bytes[3])
}

fn check(corpus: &[&str], is64: bool) {
    for line in corpus {
        let word = encode_line(line, is64);
        // arch is known here, so ambiguous words can't be guessed wrong
        let decoded = arm_enc::decode::decode_line_arch(&to_hex(word), is64);
        assert!(!decoded.starts_with("error"), "{} -> {:#010X}: {}", line, word, decoded);
        let reencoded = encode_line(&decoded, is64);
        assert_eq!(word, reencoded, "{} decoded as '{}'", line, decoded);
    }
}

#[test]
fn a64_roundtrip() {
    check(A64, true);
}

#[test]
fn a32_roundtrip() {
    check(A32, false);
}

#[test]
fn uppercase_hex() {
    let out = arm_enc::encode_line("mov x0, x1".to_string());
    assert!(out.starts_with("E00301AA:"), "got {}", out);
}

#[test]
fn sp_with_arm32_alias_stays_arm32() {
    let out = arm_enc::encode_line("add ip, sp, #8".to_string());
    assert!(out.starts_with("08C08DE2:"), "got {}", out);
    let a64 = arm_enc::encode_line("mov x0, sp".to_string());
    assert!(a64.starts_with("E0031FAA:"), "got {}", a64);
}

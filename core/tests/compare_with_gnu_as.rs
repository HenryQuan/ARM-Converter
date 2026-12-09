use std::process::Command;
use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};

static TEST_ID: AtomicU32 = AtomicU32::new(0);

/// Integration test: compare our encoder output with GNU assembler + objdump.
const TOOLS_DIR: &str = "../python/arm_converter/tools";

/// Pull the 8-digit hex codes out of objdump -d output.
fn objdump_hex_codes(stdout: &str) -> Vec<String> {
    let mut codes = Vec::new();
    for line in stdout.lines() {
        let line = line.trim();
        // objdump format: "   addr:\thex_code\tmnemonic ..."
        if let Some(pos) = line.find(":\t") {
            let after_colon = &line[pos+2..]; // skip past ":\t"
            // hex_code is the first token (8 hex chars)
            if let Some(end) = after_colon.find(|c: char| c == '\t' || c == ' ') {
                let hex_code = &after_colon[..end];
                if hex_code.len() == 8 && hex_code.chars().all(|c| c.is_ascii_hexdigit()) {
                    codes.push(hex_code.to_string());
                }
            }
        }
    }
    codes
}

fn gnu_assemble_arm64(source: &str) -> Result<String, String> {
    let cwd = std::env::current_dir().map_err(|e| e.to_string())?;
    let as_path = cwd.join(TOOLS_DIR).join("aarch64-none-elf-as.exe");
    let objdump_path = cwd.join(TOOLS_DIR).join("aarch64-none-elf-objdump.exe");

    if !as_path.exists() || !objdump_path.exists() {
        return Err(format!("tools not found at {:?} / {:?}", as_path, objdump_path));
    }

    let id = TEST_ID.fetch_add(1, Ordering::SeqCst);
    let asm_file = cwd.join(format!("test_input_{}.s", id));
    let obj_file = cwd.join(format!("test_output_{}.o", id));
    std::fs::write(&asm_file, source).map_err(|e| e.to_string())?;

    let as_output = Command::new(&as_path)
        .arg(asm_file.to_str().unwrap()).arg("-o").arg(obj_file.to_str().unwrap())
        .output().map_err(|e| e.to_string())?;
    if !as_output.status.success() {
        let stderr = String::from_utf8_lossy(&as_output.stderr);
        let _ = std::fs::remove_file(&asm_file);
        let _ = std::fs::remove_file(&obj_file);
        return Err(format!("as failed: {}", stderr.trim()));
    }

    if !obj_file.exists() {
        let _ = std::fs::remove_file(&asm_file);
        return Err("obj file not created by as".into());
    }
    let _obj_size = std::fs::metadata(&obj_file).map_err(|e| e.to_string())?.len();

    let obj_output = Command::new(&objdump_path)
        .arg("-d").arg(obj_file.to_str().unwrap())
        .output().map_err(|e| e.to_string())?;
    if !obj_output.status.success() {
        let stderr = String::from_utf8_lossy(&obj_output.stderr);
        let _ = std::fs::remove_file(&asm_file);
        let _ = std::fs::remove_file(&obj_file);
        return Err(format!("objdump failed: {}", stderr.trim()));
    }

    let _ = std::fs::remove_file(&asm_file);
    let _ = std::fs::remove_file(&obj_file);

    let stdout = String::from_utf8_lossy(&obj_output.stdout);
    Ok(objdump_hex_codes(&stdout).join("\n"))
}

fn our_arm64(source: &str) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    for line in source.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with('.') {
            continue;
        }
        let (mnemonic, rest) = line.split_once(|c: char| c.is_whitespace()).unwrap_or((line, ""));
        let tokens = arm_enc::parser::tokenize(rest.trim());
        match arm_enc::arm64::encode(&mnemonic.to_lowercase(), &tokens) {
            Ok(code) => {
                let bytes: [u8; 4] = code.to_be_bytes();
                out.push(format!("{:02x}{:02x}{:02x}{:02x}",
                    bytes[0], bytes[1], bytes[2], bytes[3]));
            }
            Err(e) => return Err(format!("line '{}': {}", line, e.0)),
        }
    }
    Ok(out)
}

macro_rules! assert_encodes {
    ($name:ident, $source:expr) => {
        #[test]
        fn $name() {
            let source = $source;
            let gnu = match gnu_assemble_arm64(source) {
                Ok(v) => v,
                // Missing tools is fine; `as` rejecting the source is not.
                Err(e) if e.starts_with("tools not found") => {
                    eprintln!("GNU as unavailable: {}", e);
                    return;
                }
                Err(e) => panic!("GNU as rejected the source: {}", e),
            };
            let ours = match our_arm64(source) {
                Ok(v) => v,
                Err(e) => panic!("our encoder failed: {}", e),
            };
            let gnu_codes: Vec<&str> = gnu.lines().collect();
            assert_eq!(gnu_codes.len(), ours.len(),
                "line count: gnu={} ours={}", gnu_codes.len(), ours.len());
            for (i, (g, o)) in gnu_codes.iter().zip(ours.iter()).enumerate() {
                assert_eq!(*g, o, "line {}", i+1);
            }
        }
    };
}

// ── individual instruction tests ─────────────────────────────────

#[test]
fn tools_exist() {
    assert!(Path::new(&format!("{}/aarch64-none-elf-as.exe", TOOLS_DIR)).exists());
    assert!(Path::new(&format!("{}/aarch64-none-elf-objdump.exe", TOOLS_DIR)).exists());
}

assert_encodes!(test_nop, "nop\n");
assert_encodes!(test_mov_reg, "mov x0, x1\n");
assert_encodes!(test_mov_reg2, "mov x5, xzr\n");
assert_encodes!(test_mov_imm_small, "mov x0, #42\n");
assert_encodes!(test_add_imm, "add x0, x1, #42\n");
assert_encodes!(test_add_reg, "add x0, x1, x2\n");
assert_encodes!(test_add_imm_max, "add x0, x1, #4095\n");
assert_encodes!(test_sub_imm, "sub x2, x3, #42\n");
assert_encodes!(test_sub_reg, "sub x2, x3, x4\n");
assert_encodes!(test_cmp_imm, "cmp x5, #100\n");
assert_encodes!(test_cmp_reg, "cmp x5, x6\n");
assert_encodes!(test_ldr_imm, "ldr x0, [x1, #8]\n");
assert_encodes!(test_ldr_imm0, "ldr x0, [x1]\n");
assert_encodes!(test_ldr_w, "ldr w0, [x1, #8]\n");
assert_encodes!(test_str_imm, "str x2, [x3]\n");
assert_encodes!(test_str_imm_offset, "str x2, [x3, #16]\n");
assert_encodes!(test_ldp, "ldp x0, x1, [x2]\n");
assert_encodes!(test_ldp32, "ldp w0, w1, [x2]\n");
assert_encodes!(test_ldp_offset, "ldp x0, x1, [x2, #64]\n");
assert_encodes!(test_stp, "stp x3, x4, [x5, #32]\n");
assert_encodes!(test_stp32, "stp w3, w4, [x5, #32]\n");
assert_encodes!(test_ret, "ret\n");
assert_encodes!(test_ret_reg, "ret x5\n");
assert_encodes!(test_mov_imm_16bit, "mov x0, #0x4000\n");
assert_encodes!(test_mov_imm_hw1, "mov x0, #0x10000\n");
assert_encodes!(test_mov_imm_hw2, "mov x0, #0x100000000\n");
assert_encodes!(test_mov_w, "mov w0, #42\n");
assert_encodes!(test_add_imm_shifted, "add x0, x1, #0xFFF000\n");

// ── new instruction tests ────────────────────────────────────────
assert_encodes!(test_and, "and x0, x1, x2\n");
assert_encodes!(test_orr, "orr x0, x1, x2\n");
assert_encodes!(test_eor, "eor x0, x1, x2\n");
assert_encodes!(test_ands, "ands x0, x1, x2\n");
assert_encodes!(test_bic, "bic x0, x1, x2\n");
assert_encodes!(test_lsl, "lsl x3, x4, #5\n");
assert_encodes!(test_pre_idx, "ldr x0, [x1, #8]!\n");
assert_encodes!(test_post_idx, "ldr x0, [x1], #8\n");
assert_encodes!(test_cinc, "cinc x0, x1, eq\n");
assert_encodes!(test_cset, "cset x0, eq\n");
assert_encodes!(test_csinc, "csinc x0, x1, x2, eq\n");
assert_encodes!(test_csinv, "csinv x0, x1, x2, eq\n");
assert_encodes!(test_csneg, "csneg x0, x1, x2, eq\n");
assert_encodes!(test_mrs, "mrs x0, nzcv\n");
assert_encodes!(test_msr, "msr nzcv, x0\n");
assert_encodes!(test_sbfiz, "sbfiz x0, x1, #5, #10\n");
assert_encodes!(test_ubfiz, "ubfiz x0, x1, #5, #10\n");
assert_encodes!(test_sbfx, "sbfx x0, x1, #3, #10\n");
assert_encodes!(test_ubfx, "ubfx x0, x1, #3, #10\n");
assert_encodes!(test_extr, "extr x0, x1, x2, #8\n");
assert_encodes!(test_adr, "adr x0, #100\n");
assert_encodes!(test_movz, "movz x0, #1, lsl #16\n");
assert_encodes!(test_movn, "movn x0, #0\n");
assert_encodes!(test_movk, "movk x0, #1, lsl #32\n");
assert_encodes!(test_neg, "neg x0, x1\n");
assert_encodes!(test_msr_x1, "msr daif, x1\n");
assert_encodes!(test_lsr, "lsr x3, x4, #5\n");
assert_encodes!(test_asr, "asr x3, x4, #5\n");
assert_encodes!(test_sxtb, "sxtb x0, w1\n");
assert_encodes!(test_sxth, "sxth x0, w1\n");
assert_encodes!(test_uxtb, "uxtb w0, w1\n");
assert_encodes!(test_uxth, "uxth w0, w1\n");
assert_encodes!(test_csel_eq, "csel x0, x1, x2, eq\n");
assert_encodes!(test_csel_ne, "csel x0, x1, x2, ne\n");
assert_encodes!(test_csel_gt, "csel x0, x1, x2, gt\n");
assert_encodes!(test_csel_le, "csel x0, x1, x2, le\n");
assert_encodes!(test_ldrb, "ldrb w0, [x1, #4]\n");
assert_encodes!(test_strb, "strb w0, [x1, #4]\n");
assert_encodes!(test_ldur_neg, "ldur x0, [x1, #-8]\n");
assert_encodes!(test_stur_neg, "stur x0, [x1, #-8]\n");

// ── quick wins ───────────────────────────────────────────────────
assert_encodes!(test_mul, "mul w8, w8, w9\n");
assert_encodes!(test_mul64, "mul x0, x1, x2\n");
assert_encodes!(test_madd, "madd w0, w11, w10, w0\n");
assert_encodes!(test_msub, "msub w0, w8, w1, w0\n");
assert_encodes!(test_mneg, "mneg x0, x1, x2\n");
assert_encodes!(test_lsl_reg, "lsl w0, w8, w9\n");
assert_encodes!(test_lsr_reg, "lsr x0, x1, x2\n");
assert_encodes!(test_asr_reg, "asr w0, w1, w2\n");
assert_encodes!(test_ror_reg, "ror x0, x1, x2\n");
assert_encodes!(test_ror_imm, "ror x0, x1, #5\n");
assert_encodes!(test_dmb, "dmb ish\n");
assert_encodes!(test_dsb, "dsb sy\n");
assert_encodes!(test_isb, "isb\n");
assert_encodes!(test_mov_neg32, "mov w8, #0xffffffff\n");
assert_encodes!(test_mov_neg64, "mov x8, #-1\n");
assert_encodes!(test_add_extend, "add x8, x0, w1, sxtw #2\n");
assert_encodes!(test_subs_extend, "subs w8, w8, w9, uxtb\n");
assert_encodes!(test_add_shifted, "add x0, x1, x2, lsl #3\n");
assert_encodes!(test_add_shifted_lsr, "add w0, w1, w2, lsr #4\n");
assert_encodes!(test_cmp_extend, "cmp w0, w1, uxtw\n");

// ── bulk test ────────────────────────────────────────────────────

const BULK_SOURCE: &str = "\
nop
mov x0, x1
mov x5, xzr
mov x0, #42
mov x0, #0x4000
mov x0, #0x10000
mov w0, #42
add x0, x1, #42
add x0, x1, x2
add x0, x1, #0xFFF000
sub x2, x3, x4
sub x2, x3, #42
cmp x5, #100
cmp x5, x6
and x0, x1, x2
orr x0, x1, x2
eor x0, x1, x2
ands x0, x1, x2
bic x0, x1, x2
lsl x3, x4, #5
lsr x3, x4, #5
asr x3, x4, #5
sxtb x0, w1
sxth x0, w1
uxtb w0, w1
uxth w0, w1
csel x0, x1, x2, eq
csel x0, x1, x2, ne
csel x0, x1, x2, gt
csel x0, x1, x2, le
ldr x0, [x1, #8]
ldr x0, [x1]
ldr w0, [x1, #8]
str x2, [x3]
str x2, [x3, #16]
ldrb w0, [x1, #4]
strb w0, [x1, #4]
ldur x0, [x1, #-8]
stur x0, [x1, #-8]
ldp x0, x1, [x2]
ldp w0, w1, [x2]
ldp x0, x1, [x2, #64]
stp x3, x4, [x5, #32]
stp w3, w4, [x5, #32]
ret
ret x5
";

#[test]
fn bulk_compare() {
    let gnu = match gnu_assemble_arm64(BULK_SOURCE) {
        Ok(v) => v,
        // Missing tools is fine; `as` rejecting the source is not.
        Err(e) if e.starts_with("tools not found") => {
            eprintln!("GNU as unavailable: {}", e);
            return;
        }
        Err(e) => panic!("GNU as rejected the source: {}", e),
    };
    let ours = match our_arm64(BULK_SOURCE) {
        Ok(v) => v,
        Err(e) => panic!("our encoder failed: {}", e),
    };

    let gnu_lines: Vec<&str> = gnu.lines().collect();
    assert_eq!(gnu_lines.len(), ours.len(),
        "line count: gnu={} ours={}", gnu_lines.len(), ours.len());

    let mut mismatches = Vec::new();
    for (i, (g, o)) in gnu_lines.iter().zip(ours.iter()).enumerate() {
        if *g != o.as_str() {
            mismatches.push((i+1, *g, o.as_str()));
        }
    }
    if !mismatches.is_empty() {
        let src_lines: Vec<&str> = BULK_SOURCE.lines().collect();
        for &(line, g, o) in &mismatches {
            let src = src_lines.get(line-1).unwrap_or(&"<?>");
            eprintln!("  line {}: {}", line, src);
            eprintln!("    gnu: {}", g);
            eprintln!("    ours: {}", o);
        }
        panic!("{} mismatches", mismatches.len());
    }
}

// ── ARM32 (arm-none-eabi) ─────────────────────────────────────────

fn gnu_assemble_arm32(source: &str) -> Result<String, String> {
    let cwd = std::env::current_dir().map_err(|e| e.to_string())?;
    let as_path = cwd.join(TOOLS_DIR).join("arm-none-eabi-as.exe");
    let objdump_path = cwd.join(TOOLS_DIR).join("arm-none-eabi-objdump.exe");

    if !as_path.exists() || !objdump_path.exists() {
        return Err(format!("tools not found at {:?} / {:?}", as_path, objdump_path));
    }

    let id = TEST_ID.fetch_add(1, Ordering::SeqCst);
    let asm_file = cwd.join(format!("test_input_{}.s", id));
    let obj_file = cwd.join(format!("test_output_{}.o", id));
    std::fs::write(&asm_file, source).map_err(|e| e.to_string())?;

    let as_output = Command::new(&as_path)
        .arg(asm_file.to_str().unwrap()).arg("-o").arg(obj_file.to_str().unwrap())
        .output().map_err(|e| e.to_string())?;
    if !as_output.status.success() {
        let stderr = String::from_utf8_lossy(&as_output.stderr);
        let _ = std::fs::remove_file(&asm_file);
        let _ = std::fs::remove_file(&obj_file);
        return Err(format!("as failed: {}", stderr.trim()));
    }

    let obj_output = Command::new(&objdump_path)
        .arg("-d").arg(obj_file.to_str().unwrap())
        .output().map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(&asm_file);
    let _ = std::fs::remove_file(&obj_file);
    if !obj_output.status.success() {
        let stderr = String::from_utf8_lossy(&obj_output.stderr);
        return Err(format!("objdump failed: {}", stderr.trim()));
    }

    let stdout = String::from_utf8_lossy(&obj_output.stdout);
    Ok(objdump_hex_codes(&stdout).join("\n"))
}

fn our_arm32(source: &str) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    for line in source.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with('.') {
            continue;
        }
        let (mnemonic, rest) = line.split_once(|c: char| c.is_whitespace()).unwrap_or((line, ""));
        let tokens = arm_enc::parser::tokenize(rest.trim());
        match arm_enc::arm32::encode(&mnemonic.to_lowercase(), &tokens) {
            Ok(code) => {
                let bytes: [u8; 4] = code.to_be_bytes();
                out.push(format!("{:02x}{:02x}{:02x}{:02x}",
                    bytes[0], bytes[1], bytes[2], bytes[3]));
            }
            Err(e) => return Err(format!("line '{}': {}", line, e.0)),
        }
    }
    Ok(out)
}

macro_rules! assert_encodes_a32 {
    ($name:ident, $source:expr) => {
        #[test]
        fn $name() {
            let source = $source;
            let gnu = match gnu_assemble_arm32(source) {
                Ok(v) => v,
                // Missing tools is fine; `as` rejecting the source is not.
                Err(e) if e.starts_with("tools not found") => {
                    eprintln!("GNU as unavailable: {}", e);
                    return;
                }
                Err(e) => panic!("GNU as rejected the source: {}", e),
            };
            let ours = match our_arm32(source) {
                Ok(v) => v,
                Err(e) => panic!("our encoder failed: {}", e),
            };
            let gnu_codes: Vec<&str> = gnu.lines().collect();
            assert_eq!(gnu_codes.len(), ours.len(),
                "line count: gnu={} ours={}", gnu_codes.len(), ours.len());
            for (i, (g, o)) in gnu_codes.iter().zip(ours.iter()).enumerate() {
                assert_eq!(*g, o, "line {}", i+1);
            }
        }
    };
}

// ── A32 conditional suffix tests ──────────────────────────────────

assert_encodes_a32!(test_movne, "movne r0, r1\n");
assert_encodes_a32!(test_addeq, "addeq r0, r1, #42\n");
assert_encodes_a32!(test_cmpne, "cmpne r0, #1\n");
assert_encodes_a32!(test_ldreq, "ldreq r0, [r1, #8]\n");
assert_encodes_a32!(test_strne_neg, "strne r0, [r1, #-8]\n");
assert_encodes_a32!(test_teq, "teq r0, #1\n");
assert_encodes_a32!(test_teqne, "teqne r0, #1\n");

// ── branches ──────────────────────────────────────────────────────

// GAS rejects "#N" on branches; its PC-relative form is ".+N". ARM branches
// are PC-relative (PC = instruction + 8), so ".+8" is our "#0" and ".+16" is
// our "#8". "bal" is "b" + "al", a plain branch with no link bit, as GAS does.
#[test]
fn a32_branches_match_gnu_as() {
    let gnu = match gnu_assemble_arm32("blt .+8\nbal .+8\nb .+16\n") {
        Ok(v) => v,
        Err(e) if e.starts_with("tools not found") => {
            eprintln!("GNU as unavailable: {}", e);
            return;
        }
        Err(e) => panic!("GNU as rejected the source: {}", e),
    };
    let ours = match our_arm32("blt #0\nbal #0\nb #8\n") {
        Ok(v) => v,
        Err(e) => panic!("our encoder failed: {}", e),
    };
    let gnu_codes: Vec<&str> = gnu.lines().collect();
    assert_eq!(gnu_codes.len(), ours.len(),
        "line count: gnu={} ours={}", gnu_codes.len(), ours.len());
    for (i, (g, o)) in gnu_codes.iter().zip(ours.iter()).enumerate() {
        assert_eq!(*g, o.as_str(), "line {}", i + 1);
    }
}

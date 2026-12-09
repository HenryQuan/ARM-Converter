//! ARM32 (A32) instruction encoder — verified against arm-none-eabi-as.

use crate::error::{Error, Result};
use crate::parser;

const COND_AL: u32 = 0xE;

/// Parse a register for A32. Bare `sp` means r13 here, not the A64 x31.
fn reg(s: &str) -> Result<(u8, u8)> {
    if s.trim().eq_ignore_ascii_case("sp") {
        return Ok((13, 0));
    }
    let (n, w) = parser::parse_reg(s)?;
    if n > 15 {
        return Err(Error(format!("bad ARM32 register '{}'", s)));
    }
    Ok((n, w))
}

// ── encoding helpers ──────────────────────────────────────────────

/// Data processing: cond 00 I opcode:4 S Rn:4 Rd:4 operand2:12
fn data_proc(opcode: u8, s: bool, rn: u8, rd: u8, op2: u32, imm: bool) -> u32 {
    (COND_AL << 28) | ((imm as u32) << 25) | ((opcode as u32) << 21)
        | ((s as u32) << 20) | ((rn as u32 & 0xF) << 16)
        | ((rd as u32 & 0xF) << 12) | (op2 & 0xFFF)
}

/// Split an address offset into (add, magnitude). parse_imm keeps negatives
/// as two's complement, so a high bit means the base register has to subtract.
fn split_offset(offset: u64) -> (bool, u64) {
    let neg = (offset as i64) < 0;
    if neg {
        (false, offset.wrapping_neg())
    } else {
        (true, offset)
    }
}

/// ARM32 data processing immediate: 8 bits rotated right by an even amount.
fn encode_imm12(imm: u32) -> Option<u32> {
    for rot in 0..16u32 {
        let v = imm.rotate_left(rot * 2);
        if v <= 0xFF {
            return Some((rot << 8) | v);
        }
    }
    None
}

/// LDR/STR byte/word: cond 01 I P U B W L Rn:4 Rd:4 offset:12
fn ldr_str(i: bool, p: bool, u: bool, b: bool, w: bool, l: bool, rn: u8, rd: u8, off: u32) -> u32 {
    (COND_AL << 28) | (1 << 26) | ((i as u32) << 25) | ((p as u32) << 24)
        | ((u as u32) << 23) | ((b as u32) << 22) | ((w as u32) << 21)
        | ((l as u32) << 20) | ((rn as u32 & 0xF) << 16)
        | ((rd as u32 & 0xF) << 12) | (off & 0xFFF)
}

/// LDRH/STRH halfword: cond 000 P U 1 W L Rn Rd offsetH 1 S H 1 offsetL
fn ldrh_strh(p: bool, u: bool, l: bool, rn: u8, rd: u8, off: u16) -> u32 {
    let mut enc = (COND_AL << 28) | (0 << 25) | ((p as u32) << 24)
        | ((u as u32) << 23) | (1 << 22) | (0 << 21)
        | ((l as u32) << 20) | ((rn as u32 & 0xF) << 16)
        | ((rd as u32 & 0xF) << 12);
    enc |= ((off as u32 >> 4) & 0xF) << 8;
    enc |= 0xB0;
    enc |= off as u32 & 0xF;
    enc
}

/// LDM/STM: cond 100 P U S W L Rn reglist
fn ldm_stm(p: bool, u: bool, w: bool, l: bool, rn: u8, reglist: u16) -> u32 {
    (COND_AL << 28) | (0x4 << 25) | ((p as u32) << 24) | ((u as u32) << 23)
        | (0 << 22) | ((w as u32) << 21) | ((l as u32) << 20)
        | ((rn as u32 & 0xF) << 16) | (reglist as u32)
}

/// Branch: cond 101 L offset:24
fn branch(l: bool, offset: u32) -> u32 {
    (COND_AL << 28) | (0x5 << 25) | ((l as u32) << 24) | (offset & 0xFFFFFF)
}

/// Multiply: cond 0000 00 S Rd Rn Rs 1001 Rm
fn mul(s: bool, rd: u8, rn: u8, rs: u8, rm: u8) -> u32 {
    (COND_AL << 28) | (0 << 21) | ((s as u32) << 20) | ((rd as u32 & 0xF) << 16)
        | ((rn as u32 & 0xF) << 12) | ((rs as u32 & 0xF) << 8)
        | (0x9 << 4) | (rm as u32 & 0xF)
}

/// Parse register list from {r0, r1, ...} syntax
fn parse_reglist(s: &str) -> Result<u16> {
    let s = s.trim().trim_start_matches('{').trim_end_matches('}');
    let mut list = 0u16;
    for token in s.split(',') {
        let token = token.trim();
        if token.is_empty() { continue; }
        // Handle rN-rM range syntax
        if let Some((a, b)) = token.split_once('-') {
            let lo = reg(a.trim())?.0;
            let hi = reg(b.trim())?.0;
            for r in lo..=hi { list |= 1 << r; }
        } else {
            let r = reg(token)?.0;
            list |= 1 << r;
        }
    }
    Ok(list)
}

// ── dispatch ─────────────────────────────────────────────────────

pub const CONDS: [&str; 16] = [
    "eq", "ne", "cs", "cc", "mi", "pl", "vs", "vc", "hi", "ls", "ge", "lt", "gt", "le", "al", "nv",
];

/// Split "movne" into ("mov", 1). Only exact two-letter condition suffixes.
fn split_cond(m: &str) -> Option<(&str, u32)> {
    if m.len() < 3 {
        return None;
    }
    let (base, suffix) = m.split_at(m.len() - 2);
    let idx = CONDS.iter().position(|c| *c == suffix)?;
    Some((base, idx as u32))
}

/// `movne` is `mov` with bits 31-28 set to ne. The full mnemonic is tried
/// first and the suffix is only stripped when the base encodes on its own,
/// so `teq` never becomes `t` + `eq`.
pub fn encode(mnemonic: &str, operands: &[&str]) -> Result<u32> {
    let m = mnemonic.trim().to_lowercase();
    match encode_inner(&m, operands) {
        Ok(code) => Ok(code),
        Err(e) => {
            if let Some((base, cond)) = split_cond(&m) {
                if let Ok(code) = encode_inner(base, operands) {
                    return Ok((code & !0xF000_0000) | (cond << 28));
                }
            }
            Err(e)
        }
    }
}

fn encode_inner(mnemonic: &str, operands: &[&str]) -> Result<u32> {
    match mnemonic {
        "nop" => Ok(0xE1A00000),

        "dmb" | "dsb" | "isb" => {
            let opt = operands.first().copied().unwrap_or("sy").to_lowercase();
            let o = match opt.as_str() {
                "sy" => 0xF,
                "st" => 0xE,
                "ish" => 0xB,
                "ishst" => 0xA,
                "ishld" => 0x9,
                "ld" => 0xD,
                "osh" => 0x3,
                "oshst" => 0x2,
                "oshld" => 0x1,
                "nsh" => 0x7,
                "nshst" => 0x6,
                "nshld" => 0x5,
                _ => return Err(Error(format!("bad barrier option '{}'", opt))),
            };
            Ok(match mnemonic {
                "dmb" => 0xF57FF050 | o,
                "dsb" => 0xF57FF040 | o,
                _ => 0xF57FF060 | o,
            })
        }

        "bx" => {
            let rm = reg(operands.first().ok_or("bx needs Rm")?)?.0;
            Ok((COND_AL << 28) | (0x12FFF1 << 4) | (rm as u32 & 0xF))
        }

        // ── data processing ──────────────────────────────────────
        "mov" | "mvn" | "rsb" => {
            let opcode: u8 = match mnemonic { "mov" => 13, "mvn" => 15, "rsb" => 3, _ => 0 };
            let rd = reg(operands.first().ok_or("need Rd")?)?.0;
            if operands.len() < 2 { return Err(Error("need Rn/Rm".into())); }
            let last = last_rm(operands);

            if let Ok(imm) = parser::parse_imm(&last) {
                if let Some(op2) = encode_imm12(imm as u32) {
                    let rn = if mnemonic == "rsb" { reg(operands[1])?.0 } else { 0 };
                    return Ok(data_proc(opcode, false, rn, rd, op2, true));
                }
                return Err(Error("ARM32 immediate cannot be encoded".into()));
            }
            let (rm_shift, shift_kind, shift_amt, reg_shift) = parse_shifted_reg(&last)?;
            let rn = if mnemonic == "rsb" { reg(operands[1])?.0 } else { 0 };
            Ok(data_proc(opcode, false, rn, rd, encode_operand2(rm_shift, shift_kind, shift_amt, reg_shift), false))
        }

        "add" | "adds" | "sub" | "subs" | "cmp" | "and" | "orr" | "eor" | "bic" | "ands" | "tst" | "teq" => {
            let opcode: u8 = match mnemonic {
                "and" | "ands" => 0, "eor" => 1, "sub" | "subs" => 2, "rsb" => 3,
                "add" | "adds" => 4, "tst" => 8, "teq" => 9, "cmp" => 10, "orr" => 12, "bic" => 14,
                _ => 0
            };
            let s = matches!(mnemonic, "cmp" | "tst" | "teq" | "ands" | "adds" | "subs");
            let needs_rn = !matches!(mnemonic, "cmp" | "tst" | "teq");
            
            if matches!(mnemonic, "cmp" | "tst" | "teq") && operands.len() < 2 {
                return Err(Error(format!("{} needs Rn, Rm/imm", mnemonic)));
            }
            if needs_rn && operands.len() < 3 {
                return Err(Error(format!("{} needs Rd, Rn, Rm/imm", mnemonic)));
            }

            let rd = if needs_rn { reg(operands[0])?.0 } else { 0 };
            let rn = if needs_rn { reg(operands[1])?.0 } else { reg(operands[0])?.0 };
            let last = last_rm(operands);

            if let Ok(imm) = parser::parse_imm(&last) {
                if let Some(op2) = encode_imm12(imm as u32) {
                    return Ok(data_proc(opcode, s, rn, rd, op2, true));
                }
                return Err(Error("ARM32 immediate cannot be encoded".into()));
            }
            let (rm_shift, shift_kind, shift_amt, reg_shift) = parse_shifted_reg(&last)?;
            Ok(data_proc(opcode, s, rn, rd, encode_operand2(rm_shift, shift_kind, shift_amt, reg_shift), false))
        }

        // ── shifts alias: lsl/lsr/asr Rd, Rm, #n ──────────────
        "lsl" | "lsr" | "asr" => {
            if operands.len() < 3 { return Err(Error("shift needs Rd, Rm, #n".into())); }
            let rd = reg(operands[0])?.0;
            let rm = reg(operands[1])?.0;
            let shift = parser::parse_imm(operands[2])? as u8;
            if shift > 31 { return Err(Error("shift too large".into())); }
            let kind = match mnemonic { "lsl" => 0, "lsr" => 1, "asr" => 2, _ => 0 };
            // MOV Rd, Rm, lsl/lsr/asr #n
            Ok(data_proc(13, false, 0, rd, encode_operand2(rm, kind, shift, false), false))
        }

        // ── load/store word ──────────────────────────────────────
        "ldr" | "str" => {
            let l = mnemonic == "ldr";
            let rd = reg(operands.first().ok_or("need Rt")?)?.0;
            if operands.len() < 2 { return Err(Error("need [Rn, #imm]".into())); }
            let addr_str: String = operands[1..].join(", ");
            let (rn, offset) = parser::parse_address(&addr_str)?;
            let (u, mag) = split_offset(offset);
            if mag > 0xFFF { return Err(Error("offset too large (max 4095)".into())); }
            Ok(ldr_str(false, true, u, false, false, l, rn, rd, mag as u32))
        }

        // ── load/store byte ──────────────────────────────────────
        "ldrb" | "strb" => {
            let l = mnemonic == "ldrb";
            let rd = reg(operands.first().ok_or("need Rt")?)?.0;
            if operands.len() < 2 { return Err(Error("need [Rn, #imm]".into())); }
            let addr_str: String = operands[1..].join(", ");
            let (rn, offset) = parser::parse_address(&addr_str)?;
            let (u, mag) = split_offset(offset);
            if mag > 0xFFF { return Err(Error("offset too large (max 4095)".into())); }
            Ok(ldr_str(false, true, u, true, false, l, rn, rd, mag as u32))
        }

        // ── load/store halfword ──────────────────────────────────
        "ldrh" | "strh" => {
            let l = mnemonic == "ldrh";
            let rd = reg(operands.first().ok_or("need Rt")?)?.0;
            if operands.len() < 2 { return Err(Error("need [Rn, #imm]".into())); }
            let addr_str: String = operands[1..].join(", ");
            let (rn, offset) = parser::parse_address(&addr_str)?;
            let (u, mag) = split_offset(offset);
            if mag > 255 { return Err(Error("halfword offset too large (max 255)".into())); }
            Ok(ldrh_strh(true, u, l, rn, rd, mag as u16))
        }

        // ── push/pop ─────────────────────────────────────────────
        "push" | "pop" => {
            if operands.is_empty() { return Err(Error("push/pop needs {reglist}".into())); }
            // Rejoin tokens that were split on comma inside braces
            let reglist_str: String = operands.iter().map(|s| *s).collect::<Vec<_>>().join(", ");
            let reglist = parse_reglist(&reglist_str)?;
            if mnemonic == "push" {
                // STMDB SP!, {reglist}
                Ok(ldm_stm(true, false, true, false, 13, reglist))
            } else {
                // LDMIA SP!, {reglist}
                Ok(ldm_stm(false, true, true, true, 13, reglist))
            }
        }

        // ── multiply ─────────────────────────────────────────────
        "mul" => {
            if operands.len() < 3 { return Err(Error("mul needs Rd, Rm, Rs".into())); }
            let rd = reg(operands[0])?.0;
            let rm = reg(operands[1])?.0;
            let rs = reg(operands[2])?.0;
            Ok(mul(false, rd, 0, rs, rm))
        }

        // ── branch ───────────────────────────────────────────────
        // "bal" is not handled here: the suffix stripper reads it as "b" +
        // "al", an unconditional branch with no link bit, which is what GNU
        // as produces. There is no BAL instruction in the architecture.
        "b" | "bl" => {
            let off = parser::parse_imm(operands.first().ok_or("b/bl needs offset")?)?;
            if off % 4 != 0 { return Err(Error("offset not word-aligned".into())); }
            let off_s = (off / 4) as i32;
            if off_s < -0x800000 || off_s > 0x7FFFFF { return Err(Error("offset out of range".into())); }
            Ok(branch(mnemonic == "bl", (off_s & 0xFFFFFF) as u32))
        }

        _ => Err(Error(format!("unsupported ARM32 instruction '{}'", mnemonic))),
    }
}

// ── shifted register parsing ─────────────────────────────────────

fn is_shift_word(s: &str) -> bool {
    let t = s.trim().to_ascii_lowercase();
    t.starts_with("lsl") || t.starts_with("lsr") || t.starts_with("asr") || t.starts_with("ror")
}

/// The tokenizer splits on commas, so `Rm, lsl #2` arrives as two tokens.
/// Join them back before parsing the operand.
fn last_rm(operands: &[&str]) -> String {
    let n = operands.len();
    if n >= 2 && is_shift_word(operands[n - 1]) {
        format!("{}, {}", operands[n - 2].trim(), operands[n - 1].trim())
    } else {
        operands[n - 1].trim().to_string()
    }
}

/// Parse "Rm" or "Rm, lsl #n" or "Rm, lsl Rs" into
/// (rm, shift_kind, amount_or_rs, shift_by_register).
fn parse_shifted_reg(s: &str) -> Result<(u8, u8, u8, bool)> {
    let parts: Vec<&str> = s.split(',').map(|t| t.trim()).collect();
    let rm = reg(parts[0])?.0;
    if parts.len() == 1 { return Ok((rm, 0, 0, false)); }
    let shift_part = parts[1..].join(" ").to_lowercase();
    let kind = if shift_part.starts_with("lsl") { 0 }
               else if shift_part.starts_with("lsr") { 1 }
               else if shift_part.starts_with("asr") { 2 }
               else if shift_part.starts_with("ror") { 3 }
               else { return Err(Error(format!("bad shift '{}'", parts[1]))); };
    let rest = shift_part.trim_start_matches(|c: char| c.is_ascii_alphabetic())
                         .trim().trim_start_matches('#').trim();
    if rest.is_empty() { return Ok((rm, kind, 0, false)); }
    if let Ok(n) = rest.parse::<u8>() { return Ok((rm, kind, n, false)); }
    let rs = reg(rest)?.0;
    Ok((rm, kind, rs, true))
}

/// Encode operand2 with shift. Immediate shift: bits[11:7]=amount.
/// Register shift: bit4 set, bits[11:8]=Rs.
fn encode_operand2(rm: u8, shift_kind: u8, shift_amt: u8, reg_shift: bool) -> u32 {
    let kind = (shift_kind as u32 & 3) << 5;
    let rm = rm as u32 & 0xF;
    if reg_shift {
        ((shift_amt as u32 & 0xF) << 8) | (1 << 4) | kind | rm
    } else {
        ((shift_amt as u32 & 0x1F) << 7) | kind | rm
    }
}

//! ARM32 (A32) instruction encoder — verified against arm-none-eabi-as.

use crate::error::{Error, Result};
use crate::parser;

const COND_AL: u32 = 0xE;

// ── encoding helpers ──────────────────────────────────────────────

/// Data processing: cond 00 I opcode:4 S Rn:4 Rd:4 operand2:12
fn data_proc(opcode: u8, s: bool, rn: u8, rd: u8, op2: u32, imm: bool) -> u32 {
    (COND_AL << 28) | ((imm as u32) << 25) | ((opcode as u32) << 21)
        | ((s as u32) << 20) | ((rn as u32 & 0xF) << 16)
        | ((rd as u32 & 0xF) << 12) | (op2 & 0xFFF)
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
            let lo = parser::parse_reg(a.trim())?.0;
            let hi = parser::parse_reg(b.trim())?.0;
            for r in lo..=hi { list |= 1 << r; }
        } else {
            let r = parser::parse_reg(token)?.0;
            list |= 1 << r;
        }
    }
    Ok(list)
}

// ── dispatch ─────────────────────────────────────────────────────

pub fn encode(mnemonic: &str, operands: &[&str]) -> Result<u32> {
    match mnemonic {
        "nop" => Ok(0xE1A00000),

        "bx" => {
            let rm = parser::parse_reg(operands.first().ok_or("bx needs Rm")?)?.0;
            Ok((COND_AL << 28) | (0x12FFF1 << 4) | (rm as u32 & 0xF))
        }

        // ── data processing ──────────────────────────────────────
        "mov" | "mvn" | "rsb" => {
            let opcode: u8 = match mnemonic { "mov" => 13, "mvn" => 15, "rsb" => 3, _ => 0 };
            let rd = parser::parse_reg(operands.first().ok_or("need Rd")?)?.0;
            if operands.len() < 2 { return Err(Error("need Rn/Rm".into())); }
            let last = operands[operands.len() - 1];

            if let Ok(imm) = parser::parse_imm(last) {
                if imm < 256 {
                    let rn = if mnemonic == "rsb" { parser::parse_reg(operands[1])?.0 } else { 0 };
                    return Ok(data_proc(opcode, false, rn, rd, imm as u32, true));
                }
                return Err(Error("ARM32 immediate too large (max 255)".into()));
            }
            let (rm_shift, shift_kind, shift_amt) = parse_shifted_reg(last)?;
            let rn = if mnemonic == "rsb" { parser::parse_reg(operands[1])?.0 } else { 0 };
            Ok(data_proc(opcode, false, rn, rd, encode_operand2(rm_shift, shift_kind, shift_amt), false))
        }

        "add" | "sub" | "cmp" | "and" | "orr" | "eor" | "bic" | "ands" | "tst" => {
            let opcode: u8 = match mnemonic {
                "and" | "ands" => 0, "eor" => 1, "sub" => 2, "rsb" => 3,
                "add" => 4, "tst" => 8, "cmp" => 10, "orr" => 12, "bic" => 14,
                _ => 0
            };
            let s = matches!(mnemonic, "cmp" | "tst" | "ands");
            let needs_rn = !matches!(mnemonic, "cmp" | "tst");
            
            if matches!(mnemonic, "cmp" | "tst") && operands.len() < 2 {
                return Err(Error(format!("{} needs Rn, Rm/imm", mnemonic)));
            }
            if needs_rn && operands.len() < 3 {
                return Err(Error(format!("{} needs Rd, Rn, Rm/imm", mnemonic)));
            }

            let rd = if needs_rn { parser::parse_reg(operands[0])?.0 } else { 0 };
            let rn = if needs_rn { parser::parse_reg(operands[1])?.0 } else { parser::parse_reg(operands[0])?.0 };
            let last = operands[operands.len() - 1];

            if let Ok(imm) = parser::parse_imm(last) {
                if imm < 256 {
                    return Ok(data_proc(opcode, s, rn, rd, imm as u32, true));
                }
                return Err(Error("ARM32 immediate too large (max 255)".into()));
            }
            let (rm_shift, shift_kind, shift_amt) = parse_shifted_reg(last)?;
            Ok(data_proc(opcode, s, rn, rd, encode_operand2(rm_shift, shift_kind, shift_amt), false))
        }

        // ── shifts alias: lsl/lsr/asr Rd, Rm, #n ──────────────
        "lsl" | "lsr" | "asr" => {
            if operands.len() < 3 { return Err(Error("shift needs Rd, Rm, #n".into())); }
            let rd = parser::parse_reg(operands[0])?.0;
            let rm = parser::parse_reg(operands[1])?.0;
            let shift = parser::parse_imm(operands[2])? as u8;
            if shift > 31 { return Err(Error("shift too large".into())); }
            let kind = match mnemonic { "lsl" => 0, "lsr" => 1, "asr" => 2, _ => 0 };
            // MOV Rd, Rm, lsl/lsr/asr #n
            Ok(data_proc(13, false, 0, rd, encode_operand2(rm, kind, shift), false))
        }

        // ── load/store word ──────────────────────────────────────
        "ldr" | "str" => {
            let l = mnemonic == "ldr";
            let rd = parser::parse_reg(operands.first().ok_or("need Rt")?)?.0;
            if operands.len() < 2 { return Err(Error("need [Rn, #imm]".into())); }
            let addr_str: String = operands[1..].join(", ");
            let (rn, offset) = parser::parse_address(&addr_str)?;
            if offset > 0xFFF { return Err(Error("offset too large (max 4095)".into())); }
            Ok(ldr_str(false, true, true, false, false, l, rn, rd, offset as u32))
        }

        // ── load/store byte ──────────────────────────────────────
        "ldrb" | "strb" => {
            let l = mnemonic == "ldrb";
            let rd = parser::parse_reg(operands.first().ok_or("need Rt")?)?.0;
            if operands.len() < 2 { return Err(Error("need [Rn, #imm]".into())); }
            let addr_str: String = operands[1..].join(", ");
            let (rn, offset) = parser::parse_address(&addr_str)?;
            if offset > 0xFFF { return Err(Error("offset too large (max 4095)".into())); }
            Ok(ldr_str(false, true, true, true, false, l, rn, rd, offset as u32))
        }

        // ── load/store halfword ──────────────────────────────────
        "ldrh" | "strh" => {
            let l = mnemonic == "ldrh";
            let rd = parser::parse_reg(operands.first().ok_or("need Rt")?)?.0;
            if operands.len() < 2 { return Err(Error("need [Rn, #imm]".into())); }
            let addr_str: String = operands[1..].join(", ");
            let (rn, offset) = parser::parse_address(&addr_str)?;
            if offset > 255 { return Err(Error("halfword offset too large (max 255)".into())); }
            Ok(ldrh_strh(true, true, l, rn, rd, offset as u16))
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
            let rd = parser::parse_reg(operands[0])?.0;
            let rm = parser::parse_reg(operands[1])?.0;
            let rs = parser::parse_reg(operands[2])?.0;
            Ok(mul(false, rd, 0, rs, rm))
        }

        // ── branch ───────────────────────────────────────────────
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

/// Parse "Rm" or "Rm, lsl #n" into (rm, shift_kind, shift_amount).
fn parse_shifted_reg(s: &str) -> Result<(u8, u8, u8)> {
    let parts: Vec<&str> = s.split(',').map(|t| t.trim()).collect();
    let rm = parser::parse_reg(parts[0])?.0;
    if parts.len() == 1 { return Ok((rm, 0, 0)); }
    // Format: "lsl #n", "lsr #n", "asr #n", "ror #n"
    let shift_part = parts[1..].join(" ");
    let kind = if shift_part.starts_with("lsl") || shift_part.starts_with("LSL") { 0 }
               else if shift_part.starts_with("lsr") || shift_part.starts_with("LSR") { 1 }
               else if shift_part.starts_with("asr") || shift_part.starts_with("ASR") { 2 }
               else if shift_part.starts_with("ror") || shift_part.starts_with("ROR") { 3 }
               else { 0 };
    // Extract the immediate value after the shift keyword
    let rest = shift_part.trim_start_matches(|c: char| c.is_ascii_alphabetic())
                         .trim().trim_start_matches('#').trim();
    let amt = if rest.is_empty() { 0 } else { rest.parse::<u8>().unwrap_or(0) };
    Ok((rm, kind, amt))
}

/// Encode operand2 with shift: imm[7:0] for immediate, or shift_type:shift_amt:Rm for register
fn encode_operand2(rm: u8, shift_kind: u8, shift_amt: u8) -> u32 {
    // bits[11:7]=shift_amt, bits[6:5]=shift_type, bits[3:0]=Rm
    ((shift_amt as u32 & 0x1F) << 7) | ((shift_kind as u32 & 3) << 5) | (rm as u32 & 0xF)
}

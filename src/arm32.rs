use crate::error::{Error, Result};
use crate::parser;

const COND_AL: u32 = 0xE;

/// ARM32 data processing: cond:4 00 I opcode:4 S Rn:4 Rd:4 operand2:12
fn data_proc(opcode: u8, s: bool, rn: u8, rd: u8, op2: u32, imm: bool) -> u32 {
    (COND_AL << 28) | ((imm as u32) << 25) | ((opcode as u32) << 21)
        | ((s as u32) << 20) | ((rn as u32 & 0xF) << 16)
        | ((rd as u32 & 0xF) << 12) | (op2 & 0xFFF)
}

/// ARM32 LDR/STR: cond:4 01 I P U B W L Rn:4 Rd:4 offset:12
fn ldr_str(i: bool, p: bool, u: bool, b: bool, w: bool, l: bool, rn: u8, rd: u8, off: u32) -> u32 {
    (COND_AL << 28) | (1 << 26) | ((i as u32) << 25) | ((p as u32) << 24)
        | ((u as u32) << 23) | ((b as u32) << 22) | ((w as u32) << 21)
        | ((l as u32) << 20) | ((rn as u32 & 0xF) << 16)
        | ((rd as u32 & 0xF) << 12) | (off & 0xFFF)
}

/// ARM32 branch: cond:4 101 L offset:24
fn branch(l: bool, offset: u32) -> u32 {
    (COND_AL << 28) | (0x5 << 25) | ((l as u32) << 24) | (offset & 0xFFFFFF)
}

pub fn encode(mnemonic: &str, operands: &[&str]) -> Result<u32> {
    match mnemonic {
        "nop" => Ok(0xE1A00000),
        "bx" => {
            let rm = parser::parse_reg(operands.first().ok_or("bx needs Rm")?)?.0;
            Ok((COND_AL << 28) | (0x12FFF1 << 4) | (rm as u32 & 0xF))
        }
        "mov" => {
            let rd = parser::parse_reg(operands.first().ok_or("mov needs Rd")?)?.0;
            if operands.len() < 2 { return Err(Error("mov needs Rd, Rm".into())); }
            if let Ok(imm) = parser::parse_imm(operands[1]) {
                if imm < 256 {
                    return Ok(data_proc(13, false, 0, rd, imm as u32, true));
                }
                return Err(Error("ARM32 mov immediate too large (max 255)".into()));
            }
            let rm = parser::parse_reg(operands[1])?.0;
            Ok((COND_AL << 28) | (13 << 21) | ((rd as u32 & 0xF) << 12) | (rm as u32 & 0xF))
        }
        "add" | "sub" | "cmp" => {
            let opcode: u8 = match mnemonic { "add" => 4, "sub" => 2, _ => 10 };
            let s = mnemonic == "cmp";
            if mnemonic == "cmp" && operands.len() < 2 {
                return Err(Error("cmp needs Rn, Rm".into()));
            }
            if mnemonic != "cmp" && operands.len() < 3 {
                return Err(Error("add/sub needs Rd, Rn, Rm".into()));
            }

            let rd = if mnemonic == "cmp" { 0 } else { parser::parse_reg(operands[0])?.0 };
            let rn = if mnemonic == "cmp" { parser::parse_reg(operands[0])?.0 } else { parser::parse_reg(operands[1])?.0 };
            let last = operands[operands.len() - 1];

            if let Ok(imm) = parser::parse_imm(last) {
                if imm < 256 {
                    return Ok(data_proc(opcode, s, rn, rd, imm as u32, true));
                }
                return Err(Error("ARM32 immediate too large (max 255)".into()));
            }
            let rm = parser::parse_reg(last)?.0;
            Ok(data_proc(opcode, s, rn, rd, rm as u32, false))
        }
        "ldr" | "str" => {
            let l = mnemonic == "ldr";
            let rd = parser::parse_reg(operands.first().ok_or("ldr/str needs Rt")?)?.0;
            if operands.len() < 2 { return Err(Error("ldr/str needs [Rn, #imm]".into())); }
            // Rejoin tokens split by comma inside brackets
            let addr_str: String = operands[1..].join(", ");
            let (rn, offset) = parser::parse_address(&addr_str)?;
            let off = if offset > 0xFFF { return Err(Error("offset too large (max 4095)".into())); } else { offset as u32 };
            Ok(ldr_str(false, true, true, false, false, l, rn, rd, off))
        }
        "b" | "bl" => {
            let off = parser::parse_imm(operands.first().ok_or("b/bl needs offset")?)?;
            if off % 4 != 0 { return Err(Error("branch offset not word-aligned".into())); }
            let off_s = (off / 4) as i32;
            if off_s < -0x800000 || off_s > 0x7FFFFF {
                return Err(Error("branch offset out of range".into()));
            }
            Ok(branch(mnemonic == "bl", (off_s & 0xFFFFFF) as u32))
        }
        _ => Err(Error(format!("unsupported ARM32 instruction '{}'", mnemonic))),
    }
}

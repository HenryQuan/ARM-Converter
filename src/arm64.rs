use crate::error::{Error, Result};
use crate::parser;

// ── bitfield builder ─────────────────────────────────────────────

fn inst(pairs: &[(u32, u32, u32)]) -> u32 {
    let mut out = 0u32;
    for &(val, hi, lo) in pairs {
        let nbits = hi - lo + 1;
        let mask = if nbits >= 32 { !0u32 } else { (1 << nbits) - 1 };
        out |= (val & mask) << lo;
    }
    out
}

macro_rules! ic {
    ($($val:expr, $hi:expr, $lo:expr),+ $(,)?) => {
        inst(&[$((($val) as u32, $hi, $lo)),+])
    };
}

// ── helpers ─────────────────────────────────────────────────────

fn sf_from(w: u8) -> u32 { (w == 64) as u32 }

/// Extract address from tokens split by commas (handles [Rn, #imm]).
fn get_address(operands: &[&str], start: usize) -> Result<(u8, u64)> {
    let addr_str: String = operands[start..].join(", ");
    parser::parse_address(&addr_str)
}

// ── instruction encoders (match GNU as output) ──────────────────

fn nop() -> u32 { 0xD503201F }

fn ret(rn: u8) -> u32 {
    ic![0xD65F, 31, 16, rn, 9, 5, 0, 4, 0]
}

fn b_bl(is_bl: bool, off: u32) -> u32 {
    ic![if is_bl { 0x25 } else { 0x05u32 }, 31, 26, off & 0x3FFFFFF, 25, 0]
}

/// MOVZ/MOVN: sf|opc_bit30:0:1:0:0:1:0:1|hw[1:0]|imm16[15:0]|Rd
/// opc_bit30 = (opc >> 1) & 1  (1 for MOVZ/MOVK, 0 for MOVN)
/// hw at bits[22:21], imm16 at bits[20:5], Rd at bits[4:0]
fn mov_wide(sf: u32, opc: u32, hw: u32, imm16: u16, rd: u8) -> u32 {
    let opc_b30 = (opc >> 1) & 1;  // bit30 encodes opc[1]
    let val30_23 = (opc_b30 << 7) | 0b0100101;  // 0xA5 for MOVZ, 0x25 for MOVN
    ic![sf, 31, 31, val30_23, 30, 23, hw, 22, 21, imm16, 20, 5, rd, 4, 0]
}

/// ORR (shifted register): sf 0 1 0 1 0 1 0 0 shift N 0 Rm imm6 Rn Rd
fn orr_reg(sf: u32, rm: u8, sh: u8, imm6: u8, rn: u8, rd: u8) -> u32 {
    // bits[30:24] = 0101010 for ORR (bit29=1)
    ic![sf, 31, 31, 0x2A, 30, 24, sh, 23, 22, 0, 21, 21, 0, 20, 20,
        rm, 20, 16, imm6, 15, 10, rn, 9, 5, rd, 4, 0]
}

/// ADD/SUB immediate: sf op S 1 0 0 0 1 shift 0 0 imm12 Rn Rd
/// op at bit30, S at bit29, bits[28:24] = 10001
fn addsub_imm(sf: u32, op: u32, s: u32, sh: u32, imm12: u32, rn: u8, rd: u8) -> u32 {
    // bits[30:24] = op:S:10001, bit23=0 (fixed), bit22=shift, bits[21:10]=imm12
    let val30_24 = (op << 6) | (s << 5) | 0b10001;
    ic![sf, 31, 31, val30_24, 30, 24, 0, 23, 23, sh, 22, 22, 0, 21, 21,
        imm12, 21, 10, rn, 9, 5, rd, 4, 0]
}

/// ADD/SUB (shifted register): sf op S 0 1 0 1 1 shift 0 0 Rm imm6 Rn Rd
fn addsub_reg(sf: u32, op: u32, s: u32, rm: u8, sh: u8, imm6: u8, rn: u8, rd: u8) -> u32 {
    // value at bits[30:24] = op:S:01011
    let val30_24 = (op << 6) | (s << 5) | 0b01011;
    ic![sf, 31, 31, val30_24, 30, 24, sh, 23, 22, 0, 21, 21, 0, 20, 20,
        rm, 20, 16, imm6, 15, 10, rn, 9, 5, rd, 4, 0]
}

/// LDR/STR (unsigned immediate): bits[29:24]=111001, bit23=0, bits[22:21] = V + opc
/// bit22 = is_ldr, bits[21:10]=imm12
fn ldr_str_imm(sz: u32, is_ldr: bool, imm12: u32, rn: u8, rt: u8) -> u32 {
    ic![sz, 31, 30, 0b111001, 29, 24, 0, 23, 23, is_ldr as u32, 22, 22, 0, 21, 21,
        imm12, 21, 10, rn, 9, 5, rt, 4, 0]
}

/// LDP/STP (signed offset): 64bit 0 1 0 1 0 0 1 0 V imm7 Rt2 Rn Rt1
/// bit31 = 64-bit, bit22 = L/S (1=LDP, 0=STP)
fn ldp_stp(is_64bit: bool, is_ldp: bool, imm7: u32, rn: u8, rt1: u8, rt2: u8) -> u32 {
    ic![is_64bit as u32, 31, 31, 0, 30, 30, 1, 29, 29, 0, 28, 28,
        1, 27, 27, 0, 26, 26, 0, 25, 25, 1, 24, 24, 0, 23, 23,
        is_ldp as u32, 22, 22, imm7, 21, 15, rt2, 14, 10, rn, 9, 5, rt1, 4, 0]
}

/// Try MOVZ then MOVN to encode an immediate.
fn try_mov_imm(sf: u32, val: u64, rd: u8) -> Option<u32> {
    for hw in 0..4u32 {
        let shift = hw * 16;
        if (val & !(0xFFFFu64 << shift)) == 0 {
            return Some(mov_wide(sf, 2, hw, (val >> shift) as u16, rd));
        }
    }
    for hw in 0..4u32 {
        let shift = hw * 16;
        let piece = (!val >> shift) as u16;
        let outside = val & !(0xFFFFu64 << shift);
        if outside == !0u64 << (hw * 16) || (!sf > 0 && outside == 0) {
            // MOVN: check if all other bits are 1 (will become 0 after NOT)
            // For 32-bit, upper 32 bits must be 0
            if sf == 1 || (val >> 32) == 0 {
                return Some(mov_wide(sf, 0, hw, piece, rd));
            }
        }
    }
    None
}

// ── dispatch ─────────────────────────────────────────────────────

pub fn encode(mnemonic: &str, operands: &[&str]) -> Result<u32> {
    match mnemonic {
        "nop" => Ok(nop()),
        "ret" => {
            let rn = if operands.is_empty() { 30 } else { parser::parse_reg(operands[0])?.0 };
            Ok(ret(rn))
        }
        "b" | "bl" => {
            let off = parser::parse_imm(operands.first().ok_or("b/bl needs offset")?)?;
            if off % 4 != 0 { return Err(Error("branch offset not word-aligned".into())); }
            let off_s = (off / 4) as i32;
            if off_s < -0x2000000 || off_s > 0x1FFFFFF {
                return Err(Error("branch offset out of range".into()));
            }
            Ok(b_bl(mnemonic == "bl", (off_s & 0x3FFFFFF) as u32))
        }
        "mov" => {
            if operands.len() < 2 { return Err(Error("mov needs Rd, Rm/imm".into())); }
            let (rd, wd) = parser::parse_reg(operands[0])?;
            let sf = sf_from(wd);

            if let Ok((rm, _)) = parser::parse_reg(operands[1]) {
                return Ok(orr_reg(sf, rm, 0, 0, 31, rd));
            }

            let val = parser::parse_imm(operands[1])?;
            try_mov_imm(sf, val, rd).ok_or_else(|| Error(format!("cannot encode mov #{:#x}", val)))
        }
        "add" | "sub" | "cmp" | "adds" | "subs" => {
            let op: u32 = if matches!(mnemonic, "add" | "adds") { 0 } else { 1 };
            let s: u32 = matches!(mnemonic, "cmp" | "adds" | "subs") as u32;
            let need_rd = mnemonic != "cmp";

            let rd = if need_rd { parser::parse_reg(operands[0])?.0 } else { 31 };
            let op_idx = if need_rd { 1 } else { 0 };
            let rn = parser::parse_reg(operands.get(op_idx).ok_or("need Rn")?)?.0;

            let w = parser::parse_reg(operands[0])?.1;
            let sf = sf_from(w);

            if operands.len() > op_idx + 1 {
                let last = operands[operands.len() - 1];

                if let Ok(imm) = parser::parse_imm(last) {
                    return if imm > 0xFFF {
                        if imm & 0xFFF == 0 && imm <= 0xFFF000 {
                            Ok(addsub_imm(sf, op, s, 1, (imm >> 12) as u32, rn, rd))
                        } else {
                            Err(Error("add/sub immediate out of range (max 4095)".into()))
                        }
                    } else {
                        Ok(addsub_imm(sf, op, s, 0, imm as u32, rn, rd))
                    };
                }

                let rm = parser::parse_reg(last)?.0;
                return Ok(addsub_reg(sf, op, s, rm, 0, 0, rn, rd));
            }
            Err(Error(format!("{}: need more operands", mnemonic)))
        }
        "ldr" | "str" => {
            let is_ldr = mnemonic == "ldr";
            let (rt, w) = parser::parse_reg(operands.first().ok_or("need Rt")?)?;
            if operands.len() < 2 { return Err(Error("need [Rn, #imm]".into())); }
            let (rn, offset) = get_address(operands, 1)?;

            let sz = if w == 64 { 3 } else { 2 };
            let scale = if w == 64 { 3 } else { 2 };
            let scaled = offset >> scale;
            if scaled > 0xFFF { return Err(Error("offset too large".into())); }
            if scaled << scale != offset { return Err(Error("offset not aligned to element size".into())); }
            Ok(ldr_str_imm(sz, is_ldr, scaled as u32, rn, rt))
        }
        "ldp" | "stp" => {
            let (rt1, w) = parser::parse_reg(operands.first().ok_or("need Rt1")?)?;
            let rt2 = parser::parse_reg(operands.get(1).ok_or("need Rt2")?)?.0;
            if operands.len() < 3 { return Err(Error("need [Rn, #imm]".into())); }
            let (rn, offset) = get_address(operands, 2)?;

            let is_64bit = w == 64;
            let is_ldp = mnemonic == "ldp";
            let scale = if is_64bit { 3 } else { 2 };
            if offset & ((1 << scale) - 1) != 0 { return Err(Error("offset not aligned".into())); }
            let imm7 = (offset >> scale) as i32;
            if imm7 < -64 || imm7 > 63 { return Err(Error("offset out of range".into())); }
            Ok(ldp_stp(is_64bit, is_ldp, (imm7 & 0x7F) as u32, rn, rt1, rt2))
        }
        _ => Err(Error(format!("unsupported ARM64 instruction '{}'", mnemonic))),
    }
}

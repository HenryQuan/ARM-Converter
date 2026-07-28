use crate::error::{Error, Result};

/// Parse a register name. Returns (reg_number, bit_width).
/// bit_width: 64=X, 32=W, 0=ARM32 (R0-R15, PC, LR, SP)
pub fn parse_reg(s: &str) -> Result<(u8, u8)> {
    let s = s.trim();
    // X registers 0-30
    if let Some(n) = s.strip_prefix(|c: char| c == 'x' || c == 'X') {
        if let Ok(n) = n.parse::<u8>() {
            if n <= 30 {
                return Ok((n, 64));
            }
        }
    }
    // W registers 0-30
    if let Some(n) = s.strip_prefix(|c: char| c == 'w' || c == 'W') {
        if let Ok(n) = n.parse::<u8>() {
            if n <= 30 {
                return Ok((n, 32));
            }
        }
    }
    // R registers 0-15 (ARM32)
    if let Some(n) = s.strip_prefix(|c: char| c == 'r' || c == 'R') {
        if let Ok(n) = n.parse::<u8>() {
            if n <= 15 {
                return Ok((n, 0));
            }
        }
    }
    match s.to_lowercase().as_str() {
        "xzr" | "sp" if s.starts_with('x') || s.starts_with('X') => Ok((31, 64)),
        "wzr" if s.starts_with('w') || s.starts_with('W') => Ok((31, 32)),
        "pc" => Ok((15, 0)),
        "lr" => Ok((14, 0)),
        "sp" if s.starts_with('r') || s.starts_with('R') => Ok((13, 0)),
        "sp" => Ok((31, 64)), // default SP as X31
        _ => Err(Error(format!("bad register '{}'", s))),
    }
}

/// Parse an immediate value (#123, $0x1A, 42, etc.)
pub fn parse_imm(s: &str) -> Result<u64> {
    let s = s.trim().trim_start_matches(|c: char| c == '#' || c == '$');
    if s.starts_with("0x") || s.starts_with("0X") {
        u64::from_str_radix(&s[2..], 16)
    } else {
        s.parse::<u64>()
    }
    .map_err(|_| Error(format!("bad immediate '{}'", s)))
}

/// Tokenize operands string on commas. Returns trimmed tokens.
pub fn tokenize(operands: &str) -> Vec<&str> {
    operands
        .split(',')
        .map(|t| t.trim())
        .filter(|t| !t.is_empty())
        .collect()
}

/// Check if this is an ARM64 instruction by looking at register names.
pub fn is_arm64(mnemonic: &str, operands: &[&str]) -> bool {
    // Mnemonics that are ARM64-only (or far more common in ARM64)
    match mnemonic.to_lowercase().as_str() {
        "nop" | "ret" | "ldp" | "stp" | "adrp" | "adr"
        | "b" | "bl"
        | "csel" | "cinc" | "cset" | "csinv" | "csneg"
        | "mrs" | "msr" | "sxtw" | "sxtb" | "sxth"
        | "uxtb" | "uxth" => return true,
        _ => {}
    }
    // Check operands for X/W registers (ARM64 specific)
    for op in operands {
        let clean = op.trim_start_matches('[').trim_end_matches(']').trim();
        if let Ok((_, w)) = parse_reg(clean) {
            if w == 64 || w == 32 {
                return true;
            }
        }
    }
    false
}

/// Extract address operand from `[Xn, #imm]` or `[Xn]` syntax.
/// Returns (base_reg, offset).
pub fn parse_address(s: &str) -> Result<(u8, u64)> {
    let s = s.trim().trim_start_matches('[').trim_end_matches(']');
    if let Some((reg_part, imm_part)) = s.split_once(',') {
        let rn = parse_reg(reg_part.trim())?.0;
        let off = parse_imm(imm_part.trim()).unwrap_or(0);
        Ok((rn, off))
    } else {
        let rn = parse_reg(s.trim())?.0;
        Ok((rn, 0))
    }
}

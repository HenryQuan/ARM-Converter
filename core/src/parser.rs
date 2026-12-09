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
        // ARM32 register aliases
        "sb" => Ok((9, 0)),
        "sl" => Ok((10, 0)),
        "fp" => Ok((11, 0)),
        "ip" => Ok((12, 0)),
        _ => Err(Error(format!("bad register '{}'", s))),
    }
}

/// Parse an immediate value (#123, $0x1A, -8, 42, etc.)
pub fn parse_imm(s: &str) -> Result<u64> {
    let s = s.trim().trim_start_matches(|c: char| c == '#' || c == '$');
    // decoded branches come back as "#+8", so strip a leading plus too
    let s = s.strip_prefix('+').unwrap_or(s);
    if s.starts_with('-') {
        // Negative value: parse as i64, convert to two's complement u64
        let val: i64 = s.parse().map_err(|_| Error(format!("bad immediate '{}'", s)))?;
        Ok(val as u64)
    } else if s.starts_with("0x") || s.starts_with("0X") {
        u64::from_str_radix(&s[2..], 16)
            .map_err(|_| Error(format!("bad immediate '{}'", s)))
    } else {
        s.parse::<u64>()
            .map_err(|_| Error(format!("bad immediate '{}'", s)))
    }
}

/// Tokenize operands string on commas. Returns trimmed tokens.
pub fn tokenize(operands: &str) -> Vec<&str> {
    operands
        .split(',')
        .map(|t| t.trim())
        .filter(|t| !t.is_empty())
        .collect()
}

/// Check if this is an ARM64 instruction.
pub fn is_arm64(mnemonic: &str, operands: &[&str]) -> bool {
    // ARM32-only mnemonics → not ARM64
    let m_low = mnemonic.to_lowercase();
    match m_low.as_str() {
        "push" | "pop" | "bx" | "ldm" | "stm" | "mul" | "mvn" | "tst" | "teq"
        | "ldrh" | "strh" | "ldrsb" | "ldrsh" => return false,
        _ => {}
    }
    // ARM64-only mnemonics → ARM64
    match m_low.as_str() {
        "ret" | "ldp" | "stp" | "adrp" | "adr"
        | "csel" | "csinc" | "csinv" | "csneg"
        | "cinc" | "cset"
        | "mrs" | "msr" | "sxtw" | "sxtb" | "sxth"
        | "uxtb" | "uxth" | "ldur" | "stur"
        | "sbfiz" | "ubfiz" | "sbfx" | "ubfx" | "extr"
        => return true,
        _ => {}
    }
    // Check operands for X/W registers (ARM64) or R registers (ARM32)
    let mut has_arm64 = false;
    let mut has_arm32 = false;
    for op in operands {
        let clean = op.trim_start_matches('[').trim_end_matches(']').trim()
                      .trim_start_matches('{').trim_end_matches('}').trim();
        if let Ok((_, w)) = parse_reg(clean) {
            if w == 64 || w == 32 { has_arm64 = true; }
            if w == 0 { has_arm32 = true; }
        }
    }
    if has_arm32 { return false; }
    if has_arm64 { return true; }
    // Registerless conditional branches (beq, blt) are ARM32; bare b/bl
    // stay ambiguous and fall through to the ARM64 default below.
    if m_low.len() >= 3 && m_low.starts_with('b') {
        let (base, suffix) = m_low.split_at(m_low.len() - 2);
        if matches!(base, "b" | "bl")
            && crate::arm32::CONDS.iter().any(|c| *c == suffix)
        {
            return false;
        }
    }
    // Ambiguous (e.g. bare nop, ret): default to ARM64
    true
}

/// Extract address operand from `[Xn, #imm]`, `[Xn]`, or `[Xn], #imm` syntax.
/// Returns (base_reg, offset).
pub fn parse_address(s: &str) -> Result<(u8, u64)> {
    let s = s.trim();
    // Strip outer brackets and find ] to handle "[Xn], #imm" (post-indexed) or "[Xn, #imm]"
    if let Some(brace_pos) = s.find(']') {
        // Extract content between [ and the first ]
        let inside = s[1..brace_pos].trim();
        let after = s[brace_pos+1..].trim().trim_start_matches(',').trim();
        let (rn_str, imm_str) = if let Some(comma_pos) = inside.find(',') {
            (inside[..comma_pos].trim(), Some(inside[comma_pos+1..].trim()))
        } else {
            (inside, None)
        };
        let rn = parse_reg(rn_str)?.0;
        let off = imm_str.and_then(|s| parse_imm(s).ok())
            .or_else(|| if !after.is_empty() { parse_imm(after).ok() } else { None })
            .unwrap_or(0);
        return Ok((rn, off));
    }
    // Fallback: no brackets found
    Err(Error(format!("bad address '{}'", s)))
}

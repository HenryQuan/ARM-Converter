//! Decoders that turn a 32-bit instruction word back into assembly text.
//! They mirror the encoders, so anything we can encode we can also read back.

use crate::{arm32, arm64, parser};

const CONDS: [&str; 16] = [
    "eq", "ne", "cs", "cc", "mi", "pl", "vs", "vc", "hi", "ls", "ge", "lt", "gt", "le", "al", "nv",
];

fn sext(value: u32, bits: u32) -> i64 {
    let shift = 64 - bits;
    ((value as i64) << shift) >> shift
}

fn xr(n: u32, sf: bool) -> String {
    if n == 31 {
        if sf { "xzr".to_string() } else { "wzr".to_string() }
    } else if sf {
        format!("x{}", n)
    } else {
        format!("w{}", n)
    }
}

fn xr_sp(n: u32, sf: bool) -> String {
    if n == 31 {
        "sp".to_string()
    } else if sf {
        format!("x{}", n)
    } else {
        format!("w{}", n)
    }
}

fn r32(n: u32) -> String {
    match n {
        14 => "lr".to_string(),
        15 => "pc".to_string(),
        _ => format!("r{}", n),
    }
}

fn shift_suffix(kind: u32, amount: u32) -> String {
    if amount == 0 {
        return String::new();
    }
    let name = match kind {
        0 => "lsl",
        1 => "lsr",
        2 => "asr",
        _ => "ror",
    };
    format!(", {} #{}", name, amount)
}

fn reglist(list: u32) -> String {
    let mut parts = Vec::new();
    let mut i = 0;
    while i < 16 {
        if list & (1 << i) != 0 {
            let start = i;
            while i + 1 < 16 && list & (1 << (i + 1)) != 0 {
                i += 1;
            }
            if i > start {
                parts.push(format!("r{}-r{}", start, i));
            } else {
                parts.push(format!("r{}", i));
            }
        }
        i += 1;
    }
    parts.join(", ")
}

fn decode_a64(w: u32) -> Option<String> {
    // nop
    if w == 0xD503201F {
        return Some("nop".to_string());
    }

    // ret
    if (w & 0xFFFFFC1F) == 0xD65F0000 {
        let rn = (w >> 5) & 0x1F;
        return Some(if rn == 30 {
            "ret".to_string()
        } else {
            format!("ret x{}", rn)
        });
    }

    // b / bl
    if (w & 0x7C000000) == 0x14000000 {
        let is_bl = (w >> 31) & 1 == 1;
        let imm = sext(w & 0x03FF_FFFF, 26) * 4;
        return Some(format!("{} #{:+}", if is_bl { "bl" } else { "b" }, imm));
    }

    // movz / movn aliases
    let wide = w & 0x7F80_0000;
    if wide == 0x5280_0000 || wide == 0x1280_0000 || wide == 0x7280_0000 {
        let sf = (w >> 31) & 1 == 1;
        let hw = (w >> 21) & 3;
        let imm16 = (w >> 5) & 0xFFFF;
        let shift = hw * 16;
        if wide == 0x7280_0000 {
            let tail = if shift == 0 {
                String::new()
            } else {
                format!(", lsl #{}", shift)
            };
            return Some(format!("movk {}, #{}{}", xr(w & 0x1F, sf), imm16, tail));
        }
        let value = if wide == 0x5280_0000 {
            (imm16 as u64) << shift
        } else {
            !((imm16 as u64) << shift)
        };
        return Some(format!("mov {}, #{}", xr(w & 0x1F, sf), value));
    }

    // dmb / dsb / isb
    if (w & 0xFFFFF0FF) == 0xD50330BF
        || (w & 0xFFFFF0FF) == 0xD503309F
        || (w & 0xFFFFF0FF) == 0xD50330DF
    {
        let opt = (w >> 8) & 0xF;
        let name = match opt {
            0xF => "sy",
            0xE => "st",
            0xD => "ld",
            0xB => "ish",
            0xA => "ishst",
            0x9 => "ishld",
            0x7 => "nsh",
            0x6 => "nshst",
            0x5 => "nshld",
            0x3 => "osh",
            0x2 => "oshst",
            0x1 => "oshld",
            _ => return None,
        };
        let mnemonic = match w & 0xFFFFF0FF {
            0xD50330BF => "dmb",
            0xD503309F => "dsb",
            _ => "isb",
        };
        return Some(format!("{} {}", mnemonic, name));
    }

    // mul / madd / msub (Ra = xzr is the alias)
    if (w & 0x7FE08000) == 0x1B000000 || (w & 0x7FE08000) == 0x1B008000 {
        let sf = (w >> 31) & 1 == 1;
        let is_sub = (w & 0x8000) != 0;
        let rm = (w >> 16) & 0x1F;
        let ra = (w >> 10) & 0x1F;
        let rn = (w >> 5) & 0x1F;
        let rd = w & 0x1F;
        let (d, n, m) = (xr(rd, sf), xr(rn, sf), xr(rm, sf));
        if ra == 31 {
            return Some(format!("{} {}, {}, {}", if is_sub { "mneg" } else { "mul" }, d, n, m));
        }
        return Some(format!(
            "{} {}, {}, {}, {}",
            if is_sub { "msub" } else { "madd" },
            d,
            n,
            m,
            xr(ra, sf)
        ));
    }

    // lslv / lsrv / asrv / rorv (register shift)
    let shiftv = w & 0x7FE0FC00;
    if matches!(shiftv, 0x1AC02000 | 0x1AC02400 | 0x1AC02800 | 0x1AC02C00) {
        let sf = (w >> 31) & 1 == 1;
        let rm = (w >> 16) & 0x1F;
        let rn = (w >> 5) & 0x1F;
        let rd = w & 0x1F;
        let name = match shiftv {
            0x1AC02000 => "lsl",
            0x1AC02400 => "lsr",
            0x1AC02800 => "asr",
            _ => "ror",
        };
        return Some(format!(
            "{} {}, {}, {}",
            name,
            xr(rd, sf),
            xr(rn, sf),
            xr(rm, sf)
        ));
    }

    let op7 = (w >> 24) & 0x7F;
    if matches!(op7, 0x0A | 0x2A | 0x4A | 0x6A) {
        let sf = (w >> 31) & 1 == 1;
        let sh = (w >> 22) & 3;
        let n = (w >> 21) & 1;
        let rm = (w >> 16) & 0x1F;
        let i6 = (w >> 10) & 0x3F;
        let rn = (w >> 5) & 0x1F;
        let rd = w & 0x1F;
        let name = match op7 {
            0x0A => if n == 1 { "bic" } else { "and" },
            0x2A => if n == 1 { "orn" } else { "orr" },
            0x4A => if n == 1 { "eon" } else { "eor" },
            _ => if n == 1 { "bics" } else { "ands" },
        };
        if name == "orr" && rn == 31 && sh == 0 && i6 == 0 {
            return Some(format!("mov {}, {}", xr(rd, sf), xr(rm, sf)));
        }
        return Some(format!(
            "{} {}, {}, {}{}",
            name,
            xr(rd, sf),
            xr(rn, sf),
            xr(rm, sf),
            shift_suffix(sh, i6)
        ));
    }

    // extr
    let sf = (w >> 31) & 1 == 1;
    if (w >> 24) & 0x7F == 0x13
        && (w >> 22) & 1 == 1
        && (w >> 23) & 1 == sf as u32
        && (w >> 20) & 3 == 0
    {
        let rm = (w >> 16) & 0x1F;
        let imms = (w >> 10) & 0x3F;
        let rn = (w >> 5) & 0x1F;
        let rd = w & 0x1F;
        return Some(format!(
            "extr {}, {}, {}, #{}",
            xr(rd, sf),
            xr(rn, sf),
            xr(rm, sf),
            imms
        ));
    }

    // bitfield (sbfm / ubfm)
    if op7 == 0x13 || op7 == 0x53 {
        return Some(decode_bitfield(w));
    }

    // add/sub immediate
    let op7 = (w >> 24) & 0x7F;
    if matches!(op7, 0x11 | 0x31 | 0x51 | 0x71) {
        let sf = (w >> 31) & 1 == 1;
        let sh = (w >> 22) & 1;
        let imm12 = (w >> 10) & 0xFFF;
        let rn = (w >> 5) & 0x1F;
        let rd = w & 0x1F;
        let value = if sh == 1 { imm12 << 12 } else { imm12 };
        let base = match op7 {
            0x11 => "add",
            0x31 => "adds",
            0x51 => "sub",
            _ => "subs",
        };
        if rd == 31 && (base == "subs" || base == "adds") {
            let cmp = if base == "subs" { "cmp" } else { "cmn" };
            return Some(format!("{} {}, #{}", cmp, xr_sp(rn, sf), value));
        }
        return Some(format!(
            "{} {}, {}, #{}",
            base,
            xr_sp(rd, sf),
            xr_sp(rn, sf),
            value
        ));
    }

    // add/sub extended register (bit21 set)
    if matches!(op7, 0x0B | 0x2B | 0x4B | 0x6B) && (w >> 21) & 1 == 1 {
        let sf = (w >> 31) & 1 == 1;
        let option = (w >> 13) & 7;
        let imm3 = (w >> 10) & 7;
        let rm = (w >> 16) & 0x1F;
        let rn = (w >> 5) & 0x1F;
        let rd = w & 0x1F;
        let base = match op7 {
            0x0B => "add",
            0x2B => "adds",
            0x4B => "sub",
            _ => "subs",
        };
        let ext = match option {
            0 => "uxtb",
            1 => "uxth",
            2 => "uxtw",
            3 => "uxtx",
            4 => "sxtb",
            5 => "sxth",
            6 => "sxtw",
            _ => "sxtx",
        };
        let rm_text = xr(rm, sf && matches!(option, 3 | 7));
        let extra = if imm3 > 0 {
            format!(" #{}", imm3)
        } else {
            String::new()
        };
        if rd == 31 && (base == "subs" || base == "adds") {
            let cmp = if base == "subs" { "cmp" } else { "cmn" };
            return Some(format!("{} {}, {}, {}{}", cmp, xr(rn, sf), rm_text, ext, extra));
        }
        return Some(format!(
            "{} {}, {}, {}, {}{}",
            base,
            xr(rd, sf),
            xr(rn, sf),
            rm_text,
            ext,
            extra
        ));
    }

    // add/sub register
    if matches!(op7, 0x0B | 0x2B | 0x4B | 0x6B) {
        let sf = (w >> 31) & 1 == 1;
        let sh = (w >> 22) & 3;
        let rm = (w >> 16) & 0x1F;
        let i6 = (w >> 10) & 0x3F;
        let rn = (w >> 5) & 0x1F;
        let rd = w & 0x1F;
        let base = match op7 {
            0x0B => "add",
            0x2B => "adds",
            0x4B => "sub",
            _ => "subs",
        };
        if rd == 31 && (base == "subs" || base == "adds") {
            let cmp = if base == "subs" { "cmp" } else { "cmn" };
            return Some(format!(
                "{} {}, {}{}",
                cmp,
                xr(rn, sf),
                xr(rm, sf),
                shift_suffix(sh, i6)
            ));
        }
        return Some(format!(
            "{} {}, {}, {}{}",
            base,
            xr(rd, sf),
            xr(rn, sf),
            xr(rm, sf),
            shift_suffix(sh, i6)
        ));
    }

    // conditional select
    let cond_field = (w >> 23) & 0xFF;
    if cond_field == 0x35 || cond_field == 0xB5 {
        return Some(decode_cond_select(w));
    }

    // mrs / msr
    for &(name, mrs, msr) in &[
        ("nzcv", 0xD53B4200u32, 0xD51B4200u32),
        ("daif", 0xD53B4220, 0xD51B4220),
        ("currentel", 0xD5384240, 0xD5184240),
        ("spsel", 0xD5384200, 0xD5184200),
    ] {
        if (w & !0x1F) == mrs {
            return Some(format!("mrs {}, {}", xr(w & 0x1F, true), name));
        }
        if (w & !0x1F) == msr {
            return Some(format!("msr {}, {}", name, xr(w & 0x1F, true)));
        }
    }

    // adr
    if (w & 0x1F00_0000) == 0x1000_0000 {
        let imm = ((w >> 5) & 0x7FFFF) << 2 | ((w >> 29) & 3);
        let off = sext(imm, 21);
        return Some(format!("adr {}, #{:+}", xr(w & 0x1F, true), off));
    }

    // load/store unsigned offset
    if (w >> 24) & 0x3F == 0x39 {
        return Some(decode_ldst_unsigned(w));
    }

    // load/store unscaled / indexed
    if (w >> 24) & 0x3F == 0x38 {
        return Some(decode_ldst_indexed(w));
    }

    // ldp / stp
    if (w >> 24) & 0x7F == 0x29 {
        let is64 = (w >> 31) & 1 == 1;
        let il = (w >> 22) & 1 == 1;
        let imm7 = sext((w >> 15) & 0x7F, 7);
        let scale = if is64 { 8 } else { 4 };
        let off = imm7 * scale;
        let rn = (w >> 5) & 0x1F;
        let r1 = w & 0x1F;
        let r2 = (w >> 10) & 0x1F;
        let base = if il { "ldp" } else { "stp" };
        let addr = if off == 0 {
            format!("[{}]", xr(rn, true))
        } else {
            format!("[{}, #{:+}]", xr(rn, true), off)
        };
        return Some(format!(
            "{} {}, {}, {}",
            base,
            xr(r1, is64),
            xr(r2, is64),
            addr
        ));
    }

    None
}

fn decode_bitfield(w: u32) -> String {
    let sf = (w >> 31) & 1 == 1;
    let is_unsigned = (w >> 24) & 0x7F == 0x53;
    let mx: u32 = if sf { 63 } else { 31 };
    let size = mx + 1;
    let immr = (w >> 16) & 0x3F;
    let imms = (w >> 10) & 0x3F;
    let rn = (w >> 5) & 0x1F;
    let rd = w & 0x1F;

    let d = xr(rd, sf);
    let n = xr(rn, sf);

    if is_unsigned {
        if immr == 0 && imms == 7 {
            return format!("uxtb {}, {}", d, xr(rn, false));
        }
        if immr == 0 && imms == 15 {
            return format!("uxth {}, {}", d, xr(rn, false));
        }
        if imms == mx {
            return format!("lsr {}, {}, #{}", d, n, immr);
        }
        if immr == (imms + 1) & mx && imms < mx {
            return format!("lsl {}, {}, #{}", d, n, mx - imms);
        }
        if imms < immr {
            let lsb = (size - immr) & mx;
            return format!("ubfiz {}, {}, #{}, #{}", d, n, lsb, imms + 1);
        }
        return format!("ubfx {}, {}, #{}, #{}", d, n, immr, imms - immr + 1);
    }

    if immr == 0 && imms == 7 {
        return format!("sxtb {}, {}", d, xr(rn, false));
    }
    if immr == 0 && imms == 15 {
        return format!("sxth {}, {}", d, xr(rn, false));
    }
    if imms == mx {
        return format!("asr {}, {}, #{}", d, n, immr);
    }
    if immr == (imms + 1) & mx && imms < mx {
        return format!("lsl {}, {}, #{}", d, n, mx - imms);
    }
    if imms < immr {
        let lsb = (size - immr) & mx;
        return format!("sbfiz {}, {}, #{}, #{}", d, n, lsb, imms + 1);
    }
    format!("sbfx {}, {}, #{}, #{}", d, n, immr, imms - immr + 1)
}

fn decode_cond_select(w: u32) -> String {
    let sf = (w >> 31) & 1 == 1;
    let is_neg = (w >> 23) & 0xFF == 0xB5;
    let rm = (w >> 16) & 0x1F;
    let cond = (w >> 12) & 0xF;
    let op2 = (w >> 10) & 1 == 1;
    let rn = (w >> 5) & 0x1F;
    let rd = w & 0x1F;

    let base = match (is_neg, op2) {
        (false, false) => "csel",
        (false, true) => "csinc",
        (true, false) => "csinv",
        (true, true) => "csneg",
    };

    if base == "csinc" && rn == 31 && rm == 31 {
        return format!("cset {}, {}", xr(rd, sf), CONDS[(cond ^ 1) as usize]);
    }
    if base == "csinc" && rm == rn {
        return format!(
            "cinc {}, {}, {}",
            xr(rd, sf),
            xr(rn, sf),
            CONDS[(cond ^ 1) as usize]
        );
    }

    format!(
        "{} {}, {}, {}, {}",
        base,
        xr(rd, sf),
        xr(rn, sf),
        xr(rm, sf),
        CONDS[cond as usize]
    )
}

fn ldst_name(sz: u32, load: bool) -> Option<(&'static str, bool)> {
    // returns (mnemonic, is 64-bit register)
    match (sz, load) {
        (3, true) => Some(("ldr", true)),
        (2, true) => Some(("ldr", false)),
        (3, false) => Some(("str", true)),
        (2, false) => Some(("str", false)),
        (0, true) => Some(("ldrb", false)),
        (0, false) => Some(("strb", false)),
        _ => None,
    }
}

fn decode_ldst_unsigned(w: u32) -> String {
    let sz = (w >> 30) & 3;
    let load = (w >> 22) & 1 == 1;
    let imm12 = (w >> 10) & 0xFFF;
    let rn = (w >> 5) & 0x1F;
    let rt = w & 0x1F;
    let (name, is64) = ldst_name(sz, load).unwrap_or(("ldr", false));
    let off = imm12 << sz;
    let addr = if off == 0 {
        format!("[{}]", xr(rn, true))
    } else {
        format!("[{}, #{}]", xr(rn, true), off)
    };
    format!("{} {}, {}", name, xr(rt, is64), addr)
}

fn decode_ldst_indexed(w: u32) -> String {
    let sz = (w >> 30) & 3;
    let load = (w >> 22) & 1 == 1;
    let imm9 = sext((w >> 12) & 0x1FF, 9);
    let rn = (w >> 5) & 0x1F;
    let rt = w & 0x1F;
    let mode = (w >> 10) & 3;

    if mode == 0 {
        let name = if load { "ldur" } else { "stur" };
        return format!(
            "{} {}, [{}, #{:+}]",
            name,
            xr(rt, sz == 3),
            xr(rn, true),
            imm9
        );
    }

    let (name, is64) = ldst_name(sz, load).unwrap_or(("ldr", false));
    if mode == 1 {
        return format!(
            "{} {}, [{}], #{:+}",
            name,
            xr(rt, is64),
            xr(rn, true),
            imm9
        );
    }
    format!(
        "{} {}, [{}, #{:+}]!",
        name,
        xr(rt, is64),
        xr(rn, true),
        imm9
    )
}

fn decode_a32(w: u32) -> Option<String> {
    // barriers use cond=1111
    if (w & 0xFFFFFFF0) == 0xF57FF050
        || (w & 0xFFFFFFF0) == 0xF57FF040
        || (w & 0xFFFFFFF0) == 0xF57FF060
    {
        let opt = w & 0xF;
        let name = match opt {
            0xF => "sy",
            0xE => "st",
            0xD => "ld",
            0xB => "ish",
            0xA => "ishst",
            0x9 => "ishld",
            0x7 => "nsh",
            0x6 => "nshst",
            0x5 => "nshld",
            0x3 => "osh",
            0x2 => "oshst",
            0x1 => "oshld",
            _ => return None,
        };
        let mnemonic = match w & 0xFFFFFFF0 {
            0xF57FF050 => "dmb",
            0xF57FF040 => "dsb",
            _ => "isb",
        };
        return Some(format!("{} {}", mnemonic, name));
    }

    // Conditional instruction: decode the AL form, then glue the condition
    // suffix onto the mnemonic so "movne" round-trips.
    let cond = (w >> 28) & 0xF;
    if cond != 0xE {
        return decode_a32_cond(w, cond);
    }

    // nop
    if w == 0xE1A00000 {
        return Some("nop".to_string());
    }

    // bx
    if (w & 0x0FFFFFF0) == 0x012FFF10 {
        let rm = w & 0xF;
        return Some(format!("bx {}", if rm == 14 { "lr".to_string() } else { r32(rm) }));
    }

    // mul
    if (w & 0x0FC000F0) == 0x00000090 {
        let rd = (w >> 16) & 0xF;
        let rs = (w >> 8) & 0xF;
        let rm = w & 0xF;
        return Some(format!("mul {}, {}, {}", r32(rd), r32(rm), r32(rs)));
    }

    // b / bl
    if (w & 0x0E000000) == 0x0A000000 {
        let is_bl = (w >> 24) & 1 == 1;
        let off = sext(w & 0xFFFFFF, 24) * 4;
        return Some(format!("{} #{:+}", if is_bl { "bl" } else { "b" }, off));
    }

    // ldrh / strh
    if (w & 0x0E000000) == 0 && (w & 0xF0) == 0xB0 {
        let load = (w >> 20) & 1 == 1;
        let up = (w >> 23) & 1 == 1;
        let rn = (w >> 16) & 0xF;
        let rd = (w >> 12) & 0xF;
        let raw = ((w >> 8) & 0xF) << 4 | (w & 0xF);
        let off = if up { raw as i64 } else { -(raw as i64) };
        let name = if load { "ldrh" } else { "strh" };
        return Some(format!(
            "{} {}, [{}, #{}]",
            name,
            r32(rd),
            r32(rn),
            off
        ));
    }

    // ldm / stm (push / pop)
    if (w & 0x0E000000) == 0x08000000 {
        let p = (w >> 24) & 1 == 1;
        let u = (w >> 23) & 1 == 1;
        let l = (w >> 20) & 1 == 1;
        let rn = (w >> 16) & 0xF;
        let list = w & 0xFFFF;
        if rn == 13 && p && !u && !l {
            return Some(format!("push {{{}}}", reglist(list)));
        }
        if rn == 13 && !p && u && l {
            return Some(format!("pop {{{}}}", reglist(list)));
        }
        let name = if l { "ldm" } else { "stm" };
        return Some(format!("{} {}, {{{}}}", name, r32(rn), reglist(list)));
    }

    // ldr / str / ldrb / strb
    if (w & 0x0C000000) == 0x04000000 {
        let load = (w >> 20) & 1 == 1;
        let byte = (w >> 22) & 1 == 1;
        let up = (w >> 23) & 1 == 1;
        let rn = (w >> 16) & 0xF;
        let rd = (w >> 12) & 0xF;
        let raw = w & 0xFFF;
        let off = if up { raw as i64 } else { -(raw as i64) };
        let name = match (load, byte) {
            (true, false) => "ldr",
            (false, false) => "str",
            (true, true) => "ldrb",
            _ => "strb",
        };
        return Some(format!(
            "{} {}, [{}, #{}]",
            name,
            r32(rd),
            r32(rn),
            off
        ));
    }

    // data processing
    if (w & 0x0C000000) == 0 {
        return decode_data_proc(w);
    }

    None
}

/// Decode a conditional A32 word: force the condition to AL, decode, then
/// append the suffix to the mnemonic ("mov r0, r1" -> "movne r0, r1").
fn decode_a32_cond(w: u32, cond: u32) -> Option<String> {
    let suffix = CONDS[cond as usize];
    let al = decode_a32((w & !0xF000_0000) | 0xE000_0000)?;
    let (mnem, rest) = al.split_once(' ').unwrap_or((al.as_str(), ""));
    if rest.is_empty() {
        Some(format!("{}{}", mnem, suffix))
    } else {
        Some(format!("{}{} {}", mnem, suffix, rest))
    }
}

fn decode_data_proc(w: u32) -> Option<String> {
    let immediate = (w >> 25) & 1 == 1;
    let opcode = (w >> 21) & 0xF;
    let s = (w >> 20) & 1 == 1;
    let rn = (w >> 16) & 0xF;
    let rd = (w >> 12) & 0xF;
    let op2 = w & 0xFFF;

    let base = match opcode {
        0 => "and",
        1 => "eor",
        2 => "sub",
        3 => "rsb",
        4 => "add",
        8 => "tst",
        9 => "teq",
        10 => "cmp",
        12 => "orr",
        13 => "mov",
        14 => "bic",
        15 => "mvn",
        _ => return None,
    };

    let (operand, shift, amount, reg_shift) = if immediate {
        let imm8 = op2 & 0xFF;
        let rot = ((op2 >> 8) & 0xF) * 2;
        let value = imm8.rotate_right(rot);
        (format!("#{}", value), 0, 0, false)
    } else if (op2 >> 4) & 1 == 1 {
        let rs = (op2 >> 8) & 0xF;
        let kind = (op2 >> 5) & 3;
        let rm = op2 & 0xF;
        (r32(rm), kind, rs, true)
    } else {
        let rm = op2 & 0xF;
        let kind = (op2 >> 5) & 3;
        let amt = (op2 >> 7) & 0x1F;
        (r32(rm), kind, amt, false)
    };

    let shift_name = match shift {
        0 => "lsl",
        1 => "lsr",
        2 => "asr",
        _ => "ror",
    };
    let tail = if reg_shift {
        format!(", {} {}", shift_name, r32(amount))
    } else {
        shift_suffix(shift, amount)
    };

    if base == "mov" && !immediate && (shift != 0 || amount != 0 || reg_shift) {
        let amt = if reg_shift {
            r32(amount)
        } else {
            format!("#{}", amount)
        };
        return Some(format!("{} {}, {}, {}", shift_name, r32(rd), operand, amt));
    }

    let suffix = if s && matches!(base, "and" | "eor" | "sub" | "rsb" | "add" | "orr" | "bic") {
        "s"
    } else {
        ""
    };

    if base == "tst" || base == "cmp" || base == "teq" {
        return Some(format!("{} {}, {}", base, r32(rn), operand));
    }
    if base == "mov" || base == "mvn" {
        return Some(format!("{}{} {}, {}{}", base, suffix, r32(rd), operand, tail));
    }

    Some(format!(
        "{}{} {}, {}, {}{}",
        base,
        suffix,
        r32(rd),
        r32(rn),
        operand,
        tail
    ))
}

fn verify(text: &str, arm64: bool, word: u32) -> bool {
    let (mnemonic, rest) = text.split_once(' ').unwrap_or((text, ""));
    let tokens = parser::tokenize(rest);
    let encoded = if arm64 {
        arm64::encode(mnemonic, &tokens)
    } else {
        arm32::encode(mnemonic, &tokens)
    };
    matches!(encoded, Ok(code) if code == word)
}

fn decode_word_pref(word: u32, arch64: bool) -> Option<String> {
    // Preferred arch first, then the other. A word can be valid in both
    // (an A32 conditional str is also a plausible A64 branch), so context
    // decides; without it we guess ARM64.
    let mut unverified: Option<String> = None;
    for prefer64 in [arch64, !arch64] {
        let text = if prefer64 { decode_a64(word) } else { decode_a32(word) };
        if let Some(t) = text {
            if verify(&t, prefer64, word) {
                return Some(t);
            }
            if unverified.is_none() {
                unverified = Some(t);
            }
        }
    }
    unverified
}

fn parse_hex(token: &str) -> Option<u32> {
    let token = token.trim_end_matches(':').trim_start_matches("0x").trim_start_matches("0X");
    let digits: String = token.chars().filter(|c| c.is_ascii_hexdigit()).collect();
    if digits.len() < 8 {
        return None;
    }
    let raw = u32::from_str_radix(&digits[..8], 16).ok()?;
    Some(raw.swap_bytes())
}

/// Decode a single line of hex (8 digits, optional 0x and trailing colon).
pub fn decode_line(input: &str) -> String {
    decode_line_arch(input, true)
}

/// Decode a single line of hex with the architecture known. Words valid in
/// both ISAs (an A32 conditional str is also a plausible A64 branch) resolve
/// toward `arch64` instead of guessing ARM64.
pub fn decode_line_arch(input: &str, arch64: bool) -> String {
    let input = input.trim();
    if input.is_empty() || input.starts_with('#') || input.starts_with('.') {
        return String::new();
    }
    let token = input.split_whitespace().next().unwrap_or("");
    let word = match parse_hex(token) {
        Some(word) => word,
        None => {
            return format!(
                "error: '{}' is not hex (need 8 digits, e.g. E00301AA)",
                token
            );
        }
    };
    match decode_word_pref(word, arch64) {
        Some(text) => text,
        None => format!("error: no instruction for {}", token),
    }
}

/// Decode multiple lines of hex, one instruction per line.
pub fn decode(input: &str) -> String {
    let mut out = Vec::new();
    for line in input.lines() {
        let result = decode_line(line);
        if !result.is_empty() {
            out.push(result);
        }
    }
    out.join("\n")
}

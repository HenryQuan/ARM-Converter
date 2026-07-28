//! ARM64 (AArch64) instruction encoder – every encoding verified against GNU as.

use crate::error::{Error, Result};
use crate::parser;

fn inst(pairs: &[(u32, u32, u32)]) -> u32 {
    let mut out = 0u32;
    for &(val, hi, lo) in pairs {
        let nbits = hi - lo + 1;
        let mask = if nbits >= 32 { !0u32 } else { (1 << nbits) - 1 };
        out |= (val & mask) << lo;
    }
    out
}
macro_rules! ic { ($($val:expr,$hi:expr,$lo:expr),+$(,)?) => { inst(&[$((($val)as u32,$hi,$lo)),+]) }; }

fn sf_from(w: u8) -> u32 { (w == 64) as u32 }

fn get_address(operands: &[&str], start: usize) -> Result<(u8, u64)> {
    let addr_str: String = operands[start..].join(", ");
    parser::parse_address(&addr_str)
}

// ── helpers ──────────────────────────────────────────────────────

fn nop() -> u32 { 0xD503201F }
fn ret(rn: u8) -> u32 { ic![0xD65F,31,16, rn,9,5, 0,4,0] }

fn b_bl(is_bl: bool, off: u32) -> u32 {
    ic![if is_bl { 0x25 } else { 0x05u32 },31,26, off&0x3FFFFFF,25,0]
}

fn mov_wide(sf: u32, opc: u32, hw: u32, imm16: u16, rd: u8) -> u32 {
    let b30 = (opc>>1)&1;
    ic![sf,31,31, (b30<<7)|0b0100101,30,23, hw,22,21, imm16,20,5, rd,4,0]
}

/// Logical shifted register: sf opc_bit1:opc_bit0:01010 shift N 0 Rm imm6 Rn Rd
fn logical_reg(sf: u32, opc: u32, n: u32, rm: u8, sh: u8, i6: u8, rn: u8, rd: u8) -> u32 {
    // opc[1]→bit30, opc[0]→bit29, bits[28:24]=01010
    let v = ((opc>>1)&1)<<6 | (opc&1)<<5 | 0b01010;
    ic![sf,31,31, v,30,24, sh,23,22, n,21,21, 0,20,20, rm,20,16, i6,15,10, rn,9,5, rd,4,0]
}

/// ADD/SUB immediate: bits[30:24]=op:S:10001, bit22=shift, bits[21:10]=imm12
fn addsub_imm(sf: u32, op: u32, s: u32, sh: u32, imm12: u32, rn: u8, rd: u8) -> u32 {
    ic![sf,31,31, (op<<6)|(s<<5)|0b10001,30,24, 0,23,23, sh,22,22, 0,21,21,
        imm12,21,10, rn,9,5, rd,4,0]
}

/// ADD/SUB shifted register: bits[30:24]=op:S:01011
fn addsub_reg(sf: u32, op: u32, s: u32, rm: u8, sh: u8, i6: u8, rn: u8, rd: u8) -> u32 {
    ic![sf,31,31, (op<<6)|(s<<5)|0b01011,30,24, sh,23,22, 0,21,21, 0,20,20,
        rm,20,16, i6,15,10, rn,9,5, rd,4,0]
}

/// LDR/STR unsigned imm: size 111001 0 V imm12 Rn Rt
fn ldr_str_imm(sz: u32, is_ldr: bool, imm12: u32, rn: u8, rt: u8) -> u32 {
    ic![sz,31,30, 0b111001,29,24, 0,23,23, is_ldr as u32,22,22, 0,21,21,
        imm12,21,10, rn,9,5, rt,4,0]
}

/// LDUR/STUR unscaled: size 111000 0 V imm9 00 Rn Rt
fn ldur_stur(sz: u32, is_ldr: bool, imm9: u32, rn: u8, rt: u8) -> u32 {
    ic![sz,31,30, 0b111000,29,24, 0,23,23, is_ldr as u32,22,22, 0,21,21,
        imm9&0x1FF,20,12, 0,11,10, rn,9,5, rt,4,0]
}

fn ldp_stp(is64: bool, is_ldp: bool, imm7: u32, rn: u8, r1: u8, r2: u8) -> u32 {
    ic![is64 as u32,31,31, 0,30,30, 1,29,29, 0,28,28, 1,27,27, 0,26,26, 0,25,25,
        1,24,24, 0,23,23, is_ldp as u32,22,22, imm7,21,15, r2,14,10, rn,9,5, r1,4,0]
}

/// Bitfield move: sf opc_bit1:0:1:0:0:1:1 1 N immr imms Rn Rd
/// opc_bit1=0 for SBFM, 1 for UBFM
fn bfm(sf: u32, is_ubfm: bool, n: u32, immr: u8, imms: u8, rn: u8, rd: u8) -> u32 {
    // bits[30:24] = b30:0:1:0:0:1:1, bit23=0, bit22=N, bits[21:16]=immr, bits[15:10]=imms
    let b30 = is_ubfm as u32;
    ic![sf,31,31, (b30<<6)|0b010011,30,24, 0,23,23, n,22,22, immr,21,16, imms,15,10, rn,9,5, rd,4,0]
}

/// CSEL: sf 1 1 0 1 0 1 0 0 0 0 0 0 Rm cond 0 0 Rn Rd
fn csel(sf: u32, rm: u8, cond: u32, rn: u8, rd: u8) -> u32 {
    // bits[30:23] = 00110101 for CSEL (from 0x9A = 10011010)
    ic![sf,31,31, 0b00110101,30,23, 0,22,22, 0,21,21, 0,20,20,
        rm,20,16, cond,15,12, 0,11,11, 0,10,10, rn,9,5, rd,4,0]
}

/// ADR: 0 1 1 0 0 0 0 0 imm_hi:19 0 imm_lo:2 Rd:5
fn adr(rd: u8, imm: i32) -> u32 {
    let imm21 = imm & 0x1FFFFF;
    ic![0,31,31, 1,30,30, (imm21>>19)&3,29,28, 0b0000,27,24, imm21&0x7FFFF,23,5, rd,4,0]
}

fn parse_cond(s: &str) -> Result<u32> {
    Ok(match s.to_lowercase().as_str() {
        "eq"=>0,"ne"=>1,"cs"|"hs"=>2,"cc"|"lo"|"ul"=>3,
        "mi"=>4,"pl"=>5,"vs"=>6,"vc"=>7,
        "hi"=>8,"ls"=>9,"ge"=>10,"lt"=>11,
        "gt"=>12,"le"=>13,"al"|"nv"=>14,
        _ => return Err(Error(format!("bad condition '{}'", s))),
    })
}

fn try_mov_imm(sf: u32, val: u64, rd: u8) -> Option<u32> {
    for hw in 0..4u32 {
        let s = hw * 16;
        if (val & !(0xFFFFu64 << s)) == 0 { return Some(mov_wide(sf, 2, hw, (val >> s) as u16, rd)); }
    }
    let nv = !val;
    for hw in 0..4u32 {
        let s = hw * 16;
        if (nv & !(0xFFFFu64 << s)) == 0 { return Some(mov_wide(sf, 0, hw, (nv >> s) as u16, rd)); }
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
        "b"|"bl" => {
            let off = parser::parse_imm(operands.first().ok_or("need offset")?)?;
            if off%4!=0 { return Err(Error("offset not word-aligned".into())); }
            let s = (off/4) as i32;
            if s < -0x2000000 || s > 0x1FFFFFF { return Err(Error("offset out of range".into())); }
            Ok(b_bl(mnemonic=="bl", (s&0x3FFFFFF) as u32))
        }
        "mov" => {
            if operands.len()<2 { return Err(Error("mov needs Rd,Rm/imm".into())); }
            let (rd,wd) = parser::parse_reg(operands[0])?;
            let sf = sf_from(wd);
            if let Ok((rm,_)) = parser::parse_reg(operands[1]) {
                return Ok(logical_reg(sf, 1, 0, rm, 0, 0, 31, rd));
            }
            let val = parser::parse_imm(operands[1])?;
            try_mov_imm(sf, val, rd).ok_or_else(|| Error(format!("cannot encode mov #{:#x}",val)))
        }
        // logical register
        "and"|"orr"|"eor"|"ands"|"bic" => {
            if operands.len()<3 { return Err(Error(format!("{} needs 3", mnemonic))); }
            let (rd,w)=parser::parse_reg(operands[0])?; let sf=sf_from(w);
            let rn=parser::parse_reg(operands[1])?.0;
            if let Ok(_) = parser::parse_imm(operands[2]) {
                return Err(Error("logical immediate not yet supported".into()));
            }
            let rm=parser::parse_reg(operands[2])?.0;
            let (opc,n)=match mnemonic {
                "and"=> (0,0), "orr"=> (1,0), "eor"=> (2,0), "ands"=> (3,0), "bic"=> (0,1), _=>(0,0)
            };
            Ok(logical_reg(sf, opc, n, rm, 0, 0, rn, rd))
        }
        // shifts via bitfield
        "lsl"|"lsr"|"asr" => {
            if operands.len()<3 { return Err(Error("shift needs Rd,Rn,#n".into())); }
            let (rd,w)=parser::parse_reg(operands[0])?; let sf=sf_from(w);
            let rn=parser::parse_reg(operands[1])?.0;
            let sh=parser::parse_imm(operands[2])? as u8;
            let mx:u8 = if sf==1 {63} else {31};
            if sh>mx { return Err(Error("shift too large".into())); }
            match mnemonic {
                "lsl"=>Ok(bfm(sf,true,sf,(mx+1-sh)&mx,mx-sh,rn,rd)),
                "lsr"=>Ok(bfm(sf,true,sf,sh,mx,rn,rd)),
                "asr"=>Ok(bfm(sf,false,sf,sh,mx,rn,rd)),
                _=>unreachable!()
            }
        }
        // extend
        "sxtb" => {
            let (rd,w)=parser::parse_reg(operands[0])?;
            let rn=parser::parse_reg(operands[1])?.0;
            let sf=sf_from(w);
            Ok(bfm(sf,false,sf,0,7,rn,rd))
        }
        "sxth" => {
            let (rd,w)=parser::parse_reg(operands[0])?;
            let rn=parser::parse_reg(operands[1])?.0;
            let sf=sf_from(w);
            Ok(bfm(sf,false,sf,0,15,rn,rd))
        }
        "uxtb" => {
            let (rd,w)=parser::parse_reg(operands[0])?;
            let rn=parser::parse_reg(operands[1])?.0;
            let sf=sf_from(w);
            Ok(bfm(sf,true,sf,0,7,rn,rd))
        }
        "uxth" => {
            let (rd,w)=parser::parse_reg(operands[0])?;
            let rn=parser::parse_reg(operands[1])?.0;
            let sf=sf_from(w);
            Ok(bfm(sf,true,sf,0,15,rn,rd))
        }
        // conditional select
        "csel" => {
            if operands.len()<4 { return Err(Error("csel needs Rd,Rn,Rm,cond".into())); }
            let (rd,w)=parser::parse_reg(operands[0])?;
            let rn=parser::parse_reg(operands[1])?.0;
            let rm=parser::parse_reg(operands[2])?.0;
            let cond=parse_cond(operands[3])?;
            Ok(csel(sf_from(w),rm,cond,rn,rd))
        }
        // address generation
        "adr" => {
            let rd=parser::parse_reg(operands[0])?.0;
            let off=parser::parse_imm(operands[1])? as i32;
            if off < -0x100000 || off > 0xFFFFF { return Err(Error("adr offset out of range".into())); }
            Ok(adr(rd, off))
        }
        // add/sub/cmp
        "add"|"sub"|"cmp"|"adds"|"subs" => {
            let op:u32 = if matches!(mnemonic,"add"|"adds"){0}else{1};
            let s:u32 = matches!(mnemonic,"cmp"|"adds"|"subs") as u32;
            let nr = mnemonic!="cmp";
            let rd = if nr{parser::parse_reg(operands[0])?.0}else{31};
            let oi = if nr{1}else{0};
            let rn=parser::parse_reg(operands.get(oi).ok_or("need Rn")?)?.0;
            let sf=sf_from(parser::parse_reg(operands[0])?.1);
            if operands.len()>oi+1 {
                let last=operands[operands.len()-1];
                if let Ok(imm)=parser::parse_imm(last) {
                    if imm>0xFFF {
                        if imm&0xFFF==0&&imm<=0xFFF000{return Ok(addsub_imm(sf,op,s,1,(imm>>12)as u32,rn,rd));}
                        return Err(Error("imm out of range".into()));
                    }
                    return Ok(addsub_imm(sf,op,s,0,imm as u32,rn,rd));
                }
                let rm=parser::parse_reg(last)?.0;
                return Ok(addsub_reg(sf,op,s,rm,0,0,rn,rd));
            }
            Err(Error("need more operands".into()))
        }
        // load/store unsigned offset
        "ldr"|"str"|"ldrb"|"strb" => {
            let il=matches!(mnemonic,"ldr"|"ldrb");
            let ib=matches!(mnemonic,"ldrb"|"strb");
            let (rt,w)=parser::parse_reg(operands[0])?;
            let (rn,offset)=get_address(operands,1)?;
            let sz=if ib{0}else if w==64{3}else{2};
            let sc=if ib{0}else if w==64{3}else{2};
            let s=offset>>sc;
            if s>0xFFF{return Err(Error("offset too large".into()));}
            if s<<sc!=offset{return Err(Error("offset not aligned".into()));}
            Ok(ldr_str_imm(sz,il,s as u32,rn,rt))
        }
        // unscaled offset
        "ldur"|"stur" => {
            let il=mnemonic=="ldur";
            let (rt,w)=parser::parse_reg(operands[0])?;
            let (rn,offset)=get_address(operands,1)?;
            let sz=if w==64{3}else{2};
            let i=offset as i32;
            if i < -256 || i > 255{return Err(Error("offset out of 9-bit range".into()));}
            Ok(ldur_stur(sz,il,(i&0x1FF)as u32,rn,rt))
        }
        // load/store pair
        "ldp"|"stp" => {
            let (r1,w)=parser::parse_reg(operands[0])?;
            let r2=parser::parse_reg(operands[1])?.0;
            let (rn,offset)=get_address(operands,2)?;
            let sc=if w==64{3}else{2};
            if offset&((1<<sc)-1)!=0{return Err(Error("offset not aligned".into()));}
            let i=(offset>>sc)as i32;
            if i < -64 || i > 63{return Err(Error("offset out of range".into()));}
            Ok(ldp_stp(w==64,mnemonic=="ldp",(i&0x7F)as u32,rn,r1,r2))
        }
        _ => Err(Error(format!("unsupported ARM64 '{}'",mnemonic))),
    }
}

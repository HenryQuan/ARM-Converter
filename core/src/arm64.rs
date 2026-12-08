//! ARM64 (AArch64) instruction encoder – verified against GNU as.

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

// ── encoding helpers ──────────────────────────────────────────────

fn nop() -> u32 { 0xD503201F }
fn ret(rn: u8) -> u32 { ic![0xD65F,31,16, rn,9,5, 0,4,0] }
fn b_bl(is_bl: bool, off: u32) -> u32 {
    ic![if is_bl { 0x25 } else { 0x05u32 },31,26, off&0x3FFFFFF,25,0]
}
fn mov_wide(sf: u32, oc: u32, hw: u32, imm16: u16, rd: u8) -> u32 {
    ic![sf,31,31, (oc<<6)|0b0100101,30,23, hw,22,21, imm16,20,5, rd,4,0]
}
fn logical_reg(sf: u32, oc: u32, n: u32, rm: u8, sh: u8, i6: u8, rn: u8, rd: u8) -> u32 {
    ic![sf,31,31, ((oc>>1)&1)<<6|(oc&1)<<5|0b01010,30,24, sh,23,22, n,21,21, 0,20,20,
        rm,20,16, i6,15,10, rn,9,5, rd,4,0]
}
fn addsub_imm(sf: u32, op: u32, s: u32, sh: u32, imm12: u32, rn: u8, rd: u8) -> u32 {
    ic![sf,31,31, (op<<6)|(s<<5)|0b10001,30,24, 0,23,23, sh,22,22, 0,21,21,
        imm12,21,10, rn,9,5, rd,4,0]
}
fn addsub_reg(sf: u32, op: u32, s: u32, rm: u8, sh: u8, i6: u8, rn: u8, rd: u8) -> u32 {
    ic![sf,31,31, (op<<6)|(s<<5)|0b01011,30,24, sh,23,22, 0,21,21, 0,20,20,
        rm,20,16, i6,15,10, rn,9,5, rd,4,0]
}
fn addsub_ext(sf: u32, op: u32, s: u32, rm: u8, option: u32, imm3: u32, rn: u8, rd: u8) -> u32 {
    ic![sf,31,31, (op<<6)|(s<<5)|0b01011,30,24, 0,23,22, 1,21,21,
        rm,20,16, option,15,13, imm3,12,10, rn,9,5, rd,4,0]
}

/// uxtb/uxtw/sxtb/... with an optional `#n` shift.
fn extend_modifier(s: &str) -> Option<(u32, u32)> {
    let mut parts = s.split_whitespace();
    let name = parts.next()?.to_lowercase();
    let option = match name.as_str() {
        "uxtb" => 0,
        "uxth" => 1,
        "uxtw" => 2,
        "uxtx" => 3,
        "sxtb" => 4,
        "sxth" => 5,
        "sxtw" => 6,
        "sxtx" => 7,
        _ => return None,
    };
    let amt = parts
        .next()
        .and_then(|v| parser::parse_imm(v).ok())
        .unwrap_or(0) as u32;
    if amt > 4 { return None; }
    Some((option, amt))
}

/// lsl/lsr/asr/ror with an immediate amount.
fn shift_modifier(s: &str) -> Option<(u32, u32)> {
    let mut parts = s.split_whitespace();
    let name = parts.next()?.to_lowercase();
    let kind = match name.as_str() {
        "lsl" => 0,
        "lsr" => 1,
        "asr" => 2,
        "ror" => 3,
        _ => return None,
    };
    let amt = parts.next().and_then(|v| parser::parse_imm(v).ok())? as u32;
    if amt > 63 { return None; }
    Some((kind, amt))
}
fn ldr_str_imm(sz: u32, il: bool, imm12: u32, rn: u8, rt: u8) -> u32 {
    ic![sz,31,30, 0b111001,29,24, 0,23,23, il as u32,22,22, 0,21,21, imm12,21,10, rn,9,5, rt,4,0]
}
fn ldur_stur(sz: u32, il: bool, imm9: u32, rn: u8, rt: u8) -> u32 {
    ic![sz,31,30, 0b111000,29,24, 0,23,23, il as u32,22,22, 0,21,21, imm9&0x1FF,20,12, 0,11,10,
        rn,9,5, rt,4,0]
}
fn ldr_str_indexed(sz: u32, il: bool, imm9: u32, rn: u8, rt: u8, pre: bool) -> u32 {
    // Both pre and post: bit23=0, bit22=L/S. Only mode differs.
    // mode at bits[11:10]: 01=post-indexed, 11=pre-indexed
    ic![sz,31,30, 0b111000,29,24, 0,23,23, il as u32,22,22, 0,21,21, imm9&0x1FF,20,12,
        if pre {3} else {1},11,10, rn,9,5, rt,4,0]
}
fn ldp_stp(is64: bool, il: bool, imm7: u32, rn: u8, r1: u8, r2: u8) -> u32 {
    ic![is64 as u32,31,31, 0,30,30, 1,29,29, 0,28,28, 1,27,27, 0,26,26, 0,25,25,
        1,24,24, 0,23,23, il as u32,22,22, imm7,21,15, r2,14,10, rn,9,5, r1,4,0]
}
fn bfm(sf: u32, ub: bool, n: u32, immr: u8, imms: u8, rn: u8, rd: u8) -> u32 {
    ic![sf,31,31, ((ub as u32)<<6)|0b010011,30,24, 0,23,23, n,22,22, immr,21,16, imms,15,10,
        rn,9,5, rd,4,0]
}
fn cond_op(sf: u32, op: u32, op2: u32, rm: u8, cond: u32, rn: u8, rd: u8) -> u32 {
    // bits[30:23] = op:0:1:1:0:1:0:1, bits[11:10] = 0:op2
    ic![sf,31,31, (op<<7)|0b00110101,30,23, 0,22,22, 0,21,21, 0,20,20,
        rm,20,16, cond,15,12, 0,11,11, op2,10,10, rn,9,5, rd,4,0]
}
fn extr(sf: u32, rm: u8, imms: u8, rn: u8, rd: u8) -> u32 {
    // bits[30:24] = 0:0:1:0:0:1:1, bit23=N=sf, bit22=1 (fixed), bit21:20=00
    ic![sf,31,31, 0b0010011,30,24, sf,23,23, 1,22,22, 0,21,21, rm,20,16, imms,15,10, rn,9,5, rd,4,0]
}
fn adr(rd: u8, imm: i32) -> u32 {
    let i21 = (imm as u32) & 0x1FFFFF;
    let immlo = i21 & 3;
    let immhi = (i21 >> 2) & 0x7FFFF;
    ic![0,31,31, immlo,30,29, 0b10000,28,24, immhi,23,5, rd,4,0]
}

/// System register name → (MRS encoding, MSR encoding), base + field.
fn parse_sysreg(s: &str) -> Result<(u32, u32)> {
    Ok(match s.to_lowercase().as_str() {
        "nzcv" => (0xD53B4200, 0xD51B4200),
        "daif" => (0xD53B4220, 0xD51B4220),
        "currentel" => (0xD5384240, 0xD5184240),
        "spsel" => (0xD5384200, 0xD5184200),
        _ => return Err(Error(format!("unknown system register '{}'", s))),
    })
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
fn inv_cond(c: u32) -> u32 { c ^ 1 }

fn try_mov_imm(sf: u32, val: u64, rd: u8) -> Option<u32> {
    let mask = if sf == 1 { u64::MAX } else { 0xFFFF_FFFF };
    let val = val & mask;
    let hws = if sf == 1 { 4 } else { 2 };
    for hw in 0..hws {
        let s = hw * 16;
        if (val & !(0xFFFFu64 << s)) == 0 { return Some(mov_wide(sf, 2, hw, (val >> s) as u16, rd)); }
    }
    let nv = (!val) & mask;
    for hw in 0..hws {
        let s = hw * 16;
        if (nv & !(0xFFFFu64 << s)) == 0 {
            return Some(mov_wide(sf, 0, hw, (nv >> s) as u16, rd));
        }
    }
    None
}

// ── dispatch ─────────────────────────────────────────────────────

pub fn encode(mnemonic: &str, operands: &[&str]) -> Result<u32> {
    match mnemonic {
        "nop" => Ok(nop()),
        "ret" => Ok(ret(if operands.is_empty(){30}else{parser::parse_reg(operands[0])?.0})),

        "dmb"|"dsb"|"isb" => {
            let opt=operands.first().copied().unwrap_or("sy").to_lowercase();
            let o=match opt.as_str(){
                "sy"=>0xF,"st"=>0xE,"ish"=>0xB,"ishst"=>0xA,"ishld"=>0x9,"ld"=>0xD,
                "osh"=>0x3,"oshst"=>0x2,"oshld"=>0x1,"nsh"=>0x7,"nshst"=>0x6,"nshld"=>0x5,
                _=>return Err(Error(format!("bad barrier option '{}'",opt))),
            };
            Ok(match mnemonic{
                "dmb"=>0xD50330BF|(o<<8),
                "dsb"=>0xD503309F|(o<<8),
                _=>0xD50330DF|(o<<8),
            })
        }

        "mul"|"mneg"|"madd"|"msub" => {
            let indexed=matches!(mnemonic,"madd"|"msub");
            let need=if indexed{4}else{3};
            if operands.len()<need{return Err(Error(format!("{} needs {} registers",mnemonic,need)));}
            let(rd,w)=parser::parse_reg(operands[0])?;let sf=sf_from(w);
            let rn=parser::parse_reg(operands[1])?.0;
            let rm=parser::parse_reg(operands[2])?.0;
            let ra=if indexed{parser::parse_reg(operands[3])?.0}else{31};
            let base=if matches!(mnemonic,"mneg"|"msub"){0x1B008000u32}else{0x1B000000};
            Ok(base|(sf<<31)|((rm as u32)<<16)|((ra as u32)<<10)|((rn as u32)<<5)|(rd as u32))
        }

        "b"|"bl" => {
            let off = parser::parse_imm(operands.first().ok_or("need offset")?)?;
            if off%4!=0{return Err(Error("offset not word-aligned".into()));}
            let s=(off/4)as i32;
            if s < -0x2000000 || s > 0x1FFFFFF{return Err(Error("offset out of range".into()));}
            Ok(b_bl(mnemonic=="bl",(s&0x3FFFFFF)as u32))
        }

        "mov" => {
            if operands.len()<2{return Err(Error("mov needs Rd,Rm/imm".into()));}
            let(rd,wd)=parser::parse_reg(operands[0])?;let sf=sf_from(wd);
            if let Ok((rm,_))=parser::parse_reg(operands[1]){return Ok(logical_reg(sf,1,0,rm,0,0,31,rd));}
            let val=parser::parse_imm(operands[1])?;
            try_mov_imm(sf,val,rd).ok_or_else(||Error(format!("cannot encode mov #{:#x}",val)))
        }

        "and"|"orr"|"eor"|"ands"|"bic" => {
            if operands.len()<3{return Err(Error(format!("{} needs 3",mnemonic)));}
            let(rd,w)=parser::parse_reg(operands[0])?;let sf=sf_from(w);
            let rn=parser::parse_reg(operands[1])?.0;
            if parser::parse_imm(operands[2]).is_ok(){return Err(Error("logical imm not yet supported".into()));}
            let rm=parser::parse_reg(operands[2])?.0;
            let(oc,n)=match mnemonic{"and"=>(0,0),"orr"=>(1,0),"eor"=>(2,0),"ands"=>(3,0),"bic"=>(0,1),_=>(0,0)};
            Ok(logical_reg(sf,oc,n,rm,0,0,rn,rd))
        }

        "lsl"|"lsr"|"asr"|"ror" => {
            if operands.len()<3{return Err(Error("shift needs Rd,Rn,#n".into()));}
            let(rd,w)=parser::parse_reg(operands[0])?;let sf=sf_from(w);
            let rn=parser::parse_reg(operands[1])?.0;
            if let Ok((rm,_))=parser::parse_reg(operands[2]){
                // register amount: LSLV/LSRV/ASRV/RORV
                let base=match mnemonic{"lsl"=>0x1AC02000u32,"lsr"=>0x1AC02400,"asr"=>0x1AC02800,_=>0x1AC02C00};
                return Ok((sf<<31)|base|((rm as u32)<<16)|((rn as u32)<<5)|(rd as u32));
            }
            let sh=parser::parse_imm(operands[2])?as u8;let mx:u8=if sf==1{63}else{31};
            if sh>mx{return Err(Error("shift too large".into()));}
            match mnemonic{
                "lsl"=>Ok(bfm(sf,true,sf,(mx+1-sh)&mx,mx-sh,rn,rd)),
                "lsr"=>Ok(bfm(sf,true,sf,sh,mx,rn,rd)),
                "asr"=>Ok(bfm(sf,false,sf,sh,mx,rn,rd)),
                "ror"=>Ok(extr(sf,rn,sh,rn,rd)),
                _=>unreachable!()
            }
        }

        "sxtb"|"sxth"|"uxtb"|"uxth" => {
            let(rd,w)=parser::parse_reg(operands[0])?;let rn=parser::parse_reg(operands[1])?.0;let sf=sf_from(w);
            let(ub,imms)=match mnemonic{"sxtb"=>(false,7),"sxth"=>(false,15),"uxtb"=>(true,7),"uxth"=>(true,15),_=>unreachable!()};
            Ok(bfm(sf,ub,sf,0,imms,rn,rd))
        }

        // bitfield insert/extract aliases
        "sbfiz"|"ubfiz"|"sbfx"|"ubfx" => {
            if operands.len()<4{return Err(Error("needs Rd,Rn,#lsb,#width".into()));}
            let(rd,w)=parser::parse_reg(operands[0])?;let sf=sf_from(w);
            let rn=parser::parse_reg(operands[1])?.0;
            let lsb=parser::parse_imm(operands[2])?as u8;
            let width=parser::parse_imm(operands[3])?as u8;
            let mx:u8=if sf==1{63}else{31};
            let ub = matches!(mnemonic,"ubfiz"|"ubfx");
            match mnemonic {
                "sbfiz"|"ubfiz" => {
                    // SBFIZ/UBFIZ: immr = (-lsb) & mask, imms = width-1
                    let immr = ((mx as i8).wrapping_add(1).wrapping_sub(lsb as i8)) as u8 & mx;
                    let imms = width.wrapping_sub(1) & mx;
                    Ok(bfm(sf,ub,sf,immr,imms,rn,rd))
                }
                "sbfx"|"ubfx" => {
                    // SBFX/UBFX: immr = lsb, imms = lsb+width-1
                    Ok(bfm(sf,ub,sf,lsb,lsb+width-1,rn,rd))
                }
                _ => unreachable!()
            }
        }

        "extr" => {
            if operands.len()<4{return Err(Error("needs Rd,Rn,Rm,#lsb".into()));}
            let(rd,w)=parser::parse_reg(operands[0])?;let sf=sf_from(w);
            let rn=parser::parse_reg(operands[1])?.0;
            let rm=parser::parse_reg(operands[2])?.0;
            let lsb=parser::parse_imm(operands[3])?as u8;
            Ok(extr(sf,rm,lsb,rn,rd))
        }

        "csel"|"csinc"|"csinv"|"csneg" => {
            if operands.len()<4{return Err(Error("needs Rd,Rn,Rm,cond".into()));}
            let(rd,w)=parser::parse_reg(operands[0])?;let sf=sf_from(w);
            let rn=parser::parse_reg(operands[1])?.0;
            let rm=parser::parse_reg(operands[2])?.0;
            let cond=parse_cond(operands[3])?;
            let(op,op2)=match mnemonic{"csel"=>(0,0),"csinc"=>(0,1),"csinv"=>(1,0),"csneg"=>(1,1),_=>(0,0)};
            Ok(cond_op(sf,op,op2,rm,cond,rn,rd))
        }

        "cinc" => {
            if operands.len()<3{return Err(Error("cinc needs Rd,Rn,cond".into()));}
            let(rd,w)=parser::parse_reg(operands[0])?;let sf=sf_from(w);
            let rn=parser::parse_reg(operands[1])?.0;
            let cond=parse_cond(operands[2])?;
            Ok(cond_op(sf,0,1,rn,inv_cond(cond),rn,rd))
        }
        "cset" => {
            if operands.len()<2{return Err(Error("cset needs Rd,cond".into()));}
            let(rd,w)=parser::parse_reg(operands[0])?;let sf=sf_from(w);
            let cond=parse_cond(operands[1])?;
            Ok(cond_op(sf,0,1,31,inv_cond(cond),31,rd))
        }

        "mrs" => {
            // mrs Xt, <sysreg>
            let rd = parser::parse_reg(operands.first().ok_or("need Rd")?)?.0;
            let (base, _) = parse_sysreg(operands.get(1).ok_or("need system register")?)?;
            Ok(base | (rd as u32 & 0x1F))
        }
        "msr" => {
            // msr <sysreg>, Xn
            let (_, base) = parse_sysreg(operands.first().ok_or("need system register")?)?;
            let rn = parser::parse_reg(operands.get(1).ok_or("need Rn")?)?.0;
            Ok(base | (rn as u32 & 0x1F))
        }

        "movz"|"movn"|"movk" => {
            if operands.len()<2{return Err(Error("needs Rd,#imm".into()));}
            let(rd,w)=parser::parse_reg(operands[0])?;let sf=sf_from(w);
            let imm=parser::parse_imm(operands[1])?;
            if imm>0xFFFF{return Err(Error("16-bit immediate max".into()));}
            let hw=if operands.len()>2{
                let last=operands[operands.len()-1];
                last.find('#').and_then(|p| last[p+1..].trim().parse::<u32>().ok()).unwrap_or(0)/16
            }else{0};
            if hw>3{return Err(Error("shift out of range".into()));}
            let oc=match mnemonic{"movz"=>2,"movn"=>0,_=>3};
            Ok(mov_wide(sf,oc,hw,imm as u16,rd))
        }

        "neg"|"negs" => {
            if operands.len()<2{return Err(Error("neg needs Rd,Rm".into()));}
            let(rd,w)=parser::parse_reg(operands[0])?;let sf=sf_from(w);
            let rm=parser::parse_reg(operands[1])?.0;
            let s=matches!(mnemonic,"negs")as u32;
            Ok(addsub_reg(sf,1,s,rm,0,0,31,rd))
        }

        "adr" => {
            let rd=parser::parse_reg(operands[0])?.0;
            let off=parser::parse_imm(operands[1])?as i32;
            if off < -0x100000 || off > 0xFFFFF{return Err(Error("adr offset out of range".into()));}
            Ok(adr(rd,off))
        }

        "add"|"sub"|"cmp"|"adds"|"subs" => {
            let op:u32=if matches!(mnemonic,"add"|"adds"){0}else{1};
            let s:u32=matches!(mnemonic,"cmp"|"adds"|"subs")as u32;
            let nr=mnemonic!="cmp";
            let rd=if nr{parser::parse_reg(operands[0])?.0}else{31};
            let oi=if nr{1}else{0};
            let rn=parser::parse_reg(operands.get(oi).ok_or("need Rn")?)?.0;
            let sf=sf_from(parser::parse_reg(operands[0])?.1);
            if operands.len()>oi+1 {
                let first=operands[oi+1];
                if let Ok(imm)=parser::parse_imm(first){
                    if imm>0xFFF{
                        if imm&0xFFF==0&&imm<=0xFFF000{return Ok(addsub_imm(sf,op,s,1,(imm>>12)as u32,rn,rd));}
                        return Err(Error("imm out of range".into()));
                    }
                    return Ok(addsub_imm(sf,op,s,0,imm as u32,rn,rd));
                }
                let rm=parser::parse_reg(first)?.0;
                if operands.len()>oi+2 {
                    let modifier=operands[oi+2].trim();
                    if let Some((option,imm3))=extend_modifier(modifier){
                        return Ok(addsub_ext(sf,op,s,rm,option,imm3,rn,rd));
                    }
                    if let Some((sh,imm6))=shift_modifier(modifier){
                        return Ok(addsub_reg(sf,op,s,rm,sh as u8,imm6 as u8,rn,rd));
                    }
                    return Err(Error(format!("bad operand '{}'",modifier)));
                }
                return Ok(addsub_reg(sf,op,s,rm,0,0,rn,rd));
            }
            Err(Error("need more operands".into()))
        }

        // LDR/STR with pre/post-indexed detection
        "ldr"|"str"|"ldrb"|"strb" => {
            let il=matches!(mnemonic,"ldr"|"ldrb");
            let ib=matches!(mnemonic,"ldrb"|"strb");
            let (rt,w)=parser::parse_reg(operands[0])?;
            // Check for pre/post-indexed: the address operand may end with "!" (pre-indexed)
            // or the operand after comma is an immediate without brackets (post-indexed)
            let addr_str: String = operands[1..].join(", ");
            let has_bang = addr_str.contains('!');
            let is_post = !has_bang && addr_str.contains("],");
            // Strip ! for parse_address, then parse
            let clean = addr_str.trim().trim_end_matches('!');
            let (rn,offset)=parser::parse_address(clean)?;
            let sz=if ib{0}else if w==64{3}else{2};
            let sc=if ib{0}else if w==64{3}else{2};

            if has_bang || is_post || (offset > 0 && offset <= 0x1FF && ((offset>>sc)<<sc)!=offset) {
                let pre = has_bang;
                let i = offset as i32;
                if i < -256 || i > 255{return Err(Error("indexed offset out of 9-bit range".into()));}
                return Ok(ldr_str_indexed(sz,il,(i&0x1FF)as u32,rn,rt,pre));
            }
            // Otherwise, try unsigned offset
            let s=offset>>sc;
            if s>0xFFF{return Err(Error("offset too large".into()));}
            if s<<sc!=offset{return Err(Error("offset not aligned".into()));}
            Ok(ldr_str_imm(sz,il,s as u32,rn,rt))
        }

        "ldur"|"stur" => {
            let il=mnemonic=="ldur";
            let (rt,w)=parser::parse_reg(operands[0])?;
            let (rn,offset)=get_address(operands,1)?;
            let sz=if w==64{3}else{2};
            let i=offset as i32;
            if i < -256 || i > 255{return Err(Error("offset out of 9-bit range".into()));}
            Ok(ldur_stur(sz,il,(i&0x1FF)as u32,rn,rt))
        }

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

//! Coverage report against a corpus of real compiler output.
//!
//! The corpus is produced by `coverage/collect.sh`, which cross-compiles the
//! C sources in `coverage/src` for AArch64 and ARMv7 at several optimisation
//! levels and disassembles them with GNU objdump.
//!
//! Run with output:
//!
//! ```sh
//! cd core && cargo test --test coverage -- --nocapture
//! ```

use std::collections::BTreeMap;
use std::fs;

use arm_enc::{arm32, arm64, decode, parser};

struct Form {
    text: String,
    count: usize,
    arch64: bool,
    ok: bool,
    roundtrip: bool,
}

fn words(operands: &str) -> Vec<String> {
    parser::tokenize(operands)
        .iter()
        .map(|s| s.to_string())
        .collect()
}

/// Encode an assembly line for a known architecture, returning the 8-digit
/// uppercase hex string used by the rest of the app.
fn encode_hex(arch64: bool, line: &str) -> Result<(u32, String), String> {
    let (mn, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
    let mnemonic = mn.to_lowercase();
    let operands = words(rest.trim());
    let token_refs: Vec<&str> = operands.iter().map(|s| s.as_str()).collect();
    let word = if arch64 {
        arm64::encode(&mnemonic, &token_refs)
    } else {
        arm32::encode(&mnemonic, &token_refs)
    }
    .map_err(|e| e.0)?;
    let b = word.to_le_bytes();
    Ok((word, format!("{:02X}{:02X}{:02X}{:02X}", b[0], b[1], b[2], b[3])))
}

fn is_branch(mnemonic: &str, line: &str) -> bool {
    let m = mnemonic.trim_end_matches(|c: char| c.is_ascii_digit());
    let branchy = matches!(
        m,
        "b" | "bl" | "b.eq" | "b.ne" | "b.lt" | "b.gt" | "b.le" | "b.ge" | "b.hi" | "b.ls"
            | "b.hs" | "b.lo" | "b.mi" | "b.pl" | "b.vs" | "b.vc" | "b.cs" | "b.cc" | "b.any"
            | "b.none" | "b.all" | "b.nlast" | "b.tstop" | "beq" | "bne" | "blt" | "bgt" | "ble"
            | "bge" | "bhi" | "bls" | "bhs" | "blo" | "bmi" | "bpl" | "bvs" | "bvc" | "bcs"
            | "bcc" | "cbz" | "cbnz" | "tbz" | "tbnz"
    );
    branchy && (line.contains('<') || line.contains('>'))
}

fn has_simd_reg(line: &str) -> bool {
    line.split(|c: char| !c.is_ascii_alphanumeric() && c != '.')
        .any(|tok| {
            let bytes = tok.as_bytes();
            bytes.len() > 1
                && matches!(bytes[0], b'v' | b'q' | b'd' | b's')
                && bytes[1].is_ascii_digit()
    })
}

fn has_cond_suffix(mnemonic: &str) -> bool {
    const CONDS: [&str; 18] = [
        "eq", "ne", "cs", "hs", "cc", "lo", "mi", "pl", "vs", "vc", "hi", "ls", "ge", "lt", "gt",
        "le", "al", "nv",
    ];
    mnemonic.len() > 2
        && CONDS
            .iter()
            .any(|c| mnemonic.ends_with(c) && !mnemonic.starts_with(c))
}

/// Rough buckets for unsupported input, so the report points at work to do.
fn category(arch64: bool, mnemonic: &str, line: &str) -> &'static str {
    let fp = mnemonic.starts_with('v') || mnemonic.starts_with('f') || has_simd_reg(line);
    if fp {
        return "SIMD/FP";
    }
    if !arch64 && has_cond_suffix(mnemonic) {
        return "A32 conditional suffix";
    }
    if !arch64
        && line
            .split(|c: char| !c.is_ascii_alphanumeric())
            .any(|t| matches!(t, "fp" | "ip" | "sl" | "sb"))
    {
        return "A32 register alias";
    }
    if line.contains(" lsl ")
        || line.contains(" lsr ")
        || line.contains(" asr ")
        || line.contains(" ror ")
        || line.contains(" uxtb")
        || line.contains(" uxth")
        || line.contains(" uxtw")
        || line.contains(" sxtb")
        || line.contains(" sxth")
        || line.contains(" sxtw")
    {
        return "shift/extend operand";
    }
    if matches!(mnemonic, "and" | "orr" | "eor" | "ands" | "bic") && line.contains('#') {
        return "logical immediate";
    }
    if matches!(mnemonic, "mov" | "movz" | "movn" | "movk") && line.contains('#') {
        return "mov immediate";
    }
    "other"
}

#[test]
fn corpus_coverage() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../coverage/corpus.txt");
    let text = fs::read_to_string(path).expect("run coverage/collect.sh first");

    let mut forms: BTreeMap<(bool, String), Form> = BTreeMap::new();
    let mut total_lines = 0usize;
    let mut ok_lines = 0usize;
    let mut rt_lines = 0usize;
    let mut branch_target_fail = 0usize;
    let mut failures: BTreeMap<String, usize> = BTreeMap::new();
    let mut examples: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut cats: BTreeMap<&'static str, usize> = BTreeMap::new();
    let mut other_examples: BTreeMap<String, Vec<String>> = BTreeMap::new();
    // (arch64, mnemonic) -> failed line count, for the verbose dump below.
    let mut fail_by_arch: BTreeMap<(bool, String), usize> = BTreeMap::new();
    // category -> (mnemonic, line) -> count, for the verbose dump below.
    let mut cat_detail: BTreeMap<&'static str, BTreeMap<(String, String), usize>> =
        BTreeMap::new();

    let mut ok_a64 = 0usize;
    let mut ok_a32 = 0usize;
    let mut resolvable_a64 = 0usize;
    let mut resolvable_a32 = 0usize;

    for raw in text.lines() {
        let Some((tag, line)) = raw.split_once('\t') else { continue };
        let arch64 = tag == "a64";
        if !arch64 && tag != "a32" {
            continue;
        }
        total_lines += 1;

        let mnemonic = line.split_whitespace().next().unwrap_or("").to_lowercase();
        let label_branch = is_branch(&mnemonic, line);
        if !label_branch {
            if arch64 {
                resolvable_a64 += 1;
            } else {
                resolvable_a32 += 1;
            }
        }
        let encoded = encode_hex(arch64, line);

        let mut roundtrip = false;
        let ok = match &encoded {
            Ok((word, hex)) => {
                let decoded = decode::decode_line_arch(hex, arch64);
                if !decoded.starts_with("error") {
                    if let Ok((word2, _)) = encode_hex(arch64, decoded.trim()) {
                        roundtrip = word2 == *word;
                    }
                }
                true
            }
            Err(e) => {
                if label_branch {
                    branch_target_fail += 1;
                } else {
                    *failures.entry(mnemonic.clone()).or_default() += 1;
                    *fail_by_arch.entry((arch64, mnemonic.clone())).or_default() += 1;
                    let cat = category(arch64, &mnemonic, line);
                    *cats.entry(cat).or_default() += 1;
                    *cat_detail
                        .entry(cat)
                        .or_default()
                        .entry((mnemonic.clone(), line.to_string()))
                        .or_default() += 1;
                    if cat == "other" {
                        let list = other_examples.entry(mnemonic.clone()).or_default();
                        if list.len() < 2 {
                            list.push(line.to_string());
                        }
                    }
                    let list = examples.entry(mnemonic.clone()).or_default();
                    if list.len() < 3 {
                        list.push(line.to_string());
                    }
                }
                let _ = e;
                false
            }
        };

        if ok {
            ok_lines += 1;
            if arch64 {
                ok_a64 += 1;
            } else {
                ok_a32 += 1;
            }
            if roundtrip {
                rt_lines += 1;
            }
        }

        let form = forms.entry((arch64, line.to_string())).or_insert(Form {
            text: line.to_string(),
            count: 0,
            arch64,
            ok,
            roundtrip,
        });
        form.count += 1;
    }

    let pct = |a: usize, b: usize| if b == 0 { 0.0 } else { a as f64 * 100.0 / b as f64 };

    let resolvable = total_lines - branch_target_fail;

    let mut unsupported: Vec<(&String, &usize)> = failures.iter().collect();
    unsupported.sort_by(|a, b| b.1.cmp(a.1));

    let mut unique_ok = 0usize;
    let mut unique_rt = 0usize;
    for f in forms.values() {
        if f.ok {
            unique_ok += 1;
        }
        if f.roundtrip {
            unique_rt += 1;
        }
    }

    let mut mnemonics: BTreeMap<String, (usize, usize)> = BTreeMap::new();
    for ((_, text_line), f) in &forms {
        let mn = text_line.split_whitespace().next().unwrap_or("").to_lowercase();
        let entry = mnemonics.entry(mn).or_insert((0, 0));
        entry.0 += 1;
        if f.ok {
            entry.1 += 1;
        }
    }
    let mn_total = mnemonics.len();
    let mn_all_ok = mnemonics.values().filter(|(a, b)| a == b).count();
    let mn_any_ok = mnemonics.values().filter(|(_, b)| *b > 0).count();

    let unique_resolvable = forms
        .keys()
        .filter(|(_, t)| {
            let mn = t.split_whitespace().next().unwrap_or("").to_lowercase();
            !is_branch(&mn, t)
        })
        .count();

    println!("\n== instruction corpus ==");
    println!("emitted lines:          {}", total_lines);
    println!(
        "  branch-to-label:      {} (excluded: needs label resolution)",
        branch_target_fail
    );
    println!("  encodable input:      {}", resolvable);
    println!(
        "  encoded:              {} ({:.1}%)",
        ok_lines,
        pct(ok_lines, resolvable)
    );
    println!(
        "  encoded + roundtrip:  {} ({:.1}%)",
        rt_lines,
        pct(rt_lines, resolvable)
    );
    println!("\nAArch64 lines:          {}  encoded {} ({:.1}%)", resolvable_a64, ok_a64, pct(ok_a64, resolvable_a64));
    println!("ARMv7 lines:            {}  encoded {} ({:.1}%)", resolvable_a32, ok_a32, pct(ok_a32, resolvable_a32));
    println!("\nunique forms:           {}", forms.len());
    println!("  encodable forms:      {}", unique_resolvable);
    println!("  encoded:              {} ({:.1}%)", unique_ok, pct(unique_ok, unique_resolvable));
    println!("  encoded + roundtrip:  {} ({:.1}%)", unique_rt, pct(unique_rt, unique_resolvable));
    println!("\ndistinct mnemonics:     {}", mn_total);
    println!("  every form encodes:   {} ({:.1}%)", mn_all_ok, pct(mn_all_ok, mn_total));
    println!("  at least one encodes: {} ({:.1}%)", mn_any_ok, pct(mn_any_ok, mn_total));

    println!("\nunsupported lines by category:");
    let failed_total: usize = cats.values().sum();
    let mut cats: Vec<(&str, usize)> = cats.into_iter().collect();
    cats.sort_by(|a, b| b.1.cmp(&a.1));
    for (cat, n) in &cats {
        println!(
            "  {:24} {:5} ({:.1}% of failures)",
            cat,
            n,
            pct(*n, failed_total)
        );
    }

    println!("\nunsupported 'other' examples:");
    let mut oe: Vec<(&String, &Vec<String>)> = other_examples.iter().collect();
    oe.sort_by_key(|(mn, _)| std::cmp::Reverse(failures.get(*mn).copied().unwrap_or(0)));
    for (mn, ex) in oe.iter().take(15) {
        println!("  {}", mn);
        for e in ex.iter() {
            println!("      {}", e);
        }
    }

    println!("\ntop unsupported mnemonics (by emitted lines):");    for (mn, n) in unsupported.iter().take(25) {
        let seen = forms
            .iter()
            .filter(|((_, t), _)| t.split_whitespace().next().unwrap_or("").to_lowercase() == **mn)
            .count();
        println!("  {:10} {:5} lines  ({} unique forms)", mn, n, seen);
        if let Some(ex) = examples.get(*mn) {
            for e in ex {
                println!("      e.g. {}", e);
            }
        }
    }

    let rt_bad: Vec<_> = forms.values().filter(|f| f.ok && !f.roundtrip).collect();
    if !rt_bad.is_empty() {
        println!("\nroundtrip failures ({}):", rt_bad.len());
        for f in rt_bad.iter().take(20) {
            println!("  {} {}", if f.arch64 { "a64" } else { "a32" }, f.text);
        }
    }

    // Verbose dump for planning work: set ARM_COV_VERBOSE=1 to print every
    // failing mnemonic split by architecture, plus a per-category breakdown.
    if std::env::var("ARM_COV_VERBOSE").is_ok() {
        println!("\n== verbose: failures by (arch, mnemonic) ==");
        let mut v: Vec<(&(bool, String), &usize)> = fail_by_arch.iter().collect();
        v.sort_by_key(|(_, n)| std::cmp::Reverse(**n));
        for ((arch64, mn), n) in v {
            println!(
                "  {} {:14} {:5}",
                if *arch64 { "a64" } else { "a32" },
                mn,
                n
            );
        }

        println!("\n== verbose: per-category mnemonic totals ==");
        // Sum each category's line counts straight from cat_detail; the earlier
        // `cats` map was already folded into a Vec for the main report.
        let cat_line_total = |cat: &str| -> usize {
            cat_detail
                .get(cat)
                .map(|d| d.values().sum())
                .unwrap_or(0)
        };
        let mut cat_names: Vec<&'static str> = cat_detail.keys().copied().collect();
        cat_names.sort_by_key(|c| std::cmp::Reverse(cat_line_total(c)));
        for cat in cat_names {
            let detail = cat_detail.get(cat).unwrap();
            // fold mnemonic -> total lines
            let mut by_mn: BTreeMap<String, usize> = BTreeMap::new();
            for ((mn, _), n) in detail {
                *by_mn.entry(mn.clone()).or_default() += n;
            }
            let mut bm: Vec<(String, usize)> = by_mn.into_iter().collect();
            bm.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
            println!(
                "\n  [{}] {} lines, {} distinct mnemonics",
                cat,
                cat_line_total(cat),
                bm.len()
            );
            for (mn, n) in bm.iter().take(40) {
                println!("      {:14} {:5}", mn, n);
            }
        }
    }

    // Not a gate yet: this test reports the current state rather than failing
    // the build. Turn into an assertion once the target is agreed.
    assert!(ok_lines > 0, "corpus did not encode anything");
}

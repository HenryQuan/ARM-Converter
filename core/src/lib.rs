pub mod error;
pub mod parser;
pub mod arm64;
pub mod arm32;
pub mod decode;

use std::ffi::{CStr, CString};

use boltffi::*;

boltffi::scaffolding!();

/// Encode a single ARM32 or ARM64 instruction.
/// Auto-detects architecture from register names (R → ARM32, X/W → ARM64).
#[export]
pub fn encode_line(input: String) -> String {
    let input = input.trim();
    if input.is_empty() || input.starts_with('#') || input.starts_with('.') {
        return String::new();
    }
    let (mnemonic, rest) = input.split_once(|c: char| c.is_whitespace()).unwrap_or((input, ""));
    let operands_str = rest.trim();
    let tokens = parser::tokenize(operands_str);
    let is_a64 = parser::is_arm64(mnemonic, &tokens);
    let result = if is_a64 {
        arm64::encode(&mnemonic.to_lowercase(), &tokens)
    } else {
        arm32::encode(&mnemonic.to_lowercase(), &tokens)
    };
    match result {
        Ok(code) => {
            let bytes: [u8; 4] = code.to_le_bytes();
            format!("{:02X}{:02X}{:02X}{:02X}:\t{}\t{}", bytes[0], bytes[1], bytes[2], bytes[3], mnemonic, operands_str)
        }
        Err(e) => format!("error: {}", e.0),
    }
}

/// Encode multiple lines of assembly (one instruction per line).
/// Returns a newline-separated string of encoded instructions.
#[export]
pub fn encode(input: String) -> String {
    let mut out = Vec::new();
    for line in input.lines() {
        let result = encode_line(line.to_string());
        if !result.is_empty() {
            out.push(result);
        }
    }
    out.join("\n")
}

/// Decode a single line of machine code hex back to assembly.
#[export]
pub fn decode_line(input: String) -> String {
    decode::decode_line(&input)
}

/// Decode multiple lines of machine code hex, one instruction per line.
#[export]
pub fn decode(input: String) -> String {
    decode::decode(&input)
}

// ── C FFI (works with any language: Python, Ruby, C, etc.) ─────

/// Encode assembly to hex. Caller owns the returned string (must free with `arm_enc_free_string`).
#[no_mangle]
pub extern "C" fn arm_enc_encode(input: *const std::os::raw::c_char) -> *mut std::os::raw::c_char {
    let input = match unsafe { CStr::from_ptr(input) }.to_str() {
        Ok(s) => s,
        Err(_) => return std::ptr::null_mut(),
    };
    let result = encode(input.to_string());
    CString::new(result).unwrap_or_default().into_raw()
}

/// Free a string returned by `arm_enc_encode`.
#[no_mangle]
pub extern "C" fn arm_enc_free_string(s: *mut std::os::raw::c_char) {
    if !s.is_null() {
        unsafe { let _ = CString::from_raw(s); }
    }
}

/// Get the library version.
#[no_mangle]
pub extern "C" fn arm_enc_version() -> *mut std::os::raw::c_char {
    CString::new("0.1.0").unwrap().into_raw()
}

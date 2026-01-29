//! FFI bindings for ds-rom library.
//!
//! This module provides C-compatible FFI exports for:
//! - ROM extraction and building
//! - LZ77 compression and decompression

use std::ffi::{c_char, c_int, CStr};
use std::path::PathBuf;

use crate::compress::lz77::Lz77;
use crate::rom::{raw, Rom, RomLoadOptions, RomSaveError};

const LZ77: Lz77 = Lz77 {};

/// Result codes for FFI operations
pub const DSROM_OK: c_int = 0;
pub const DSROM_ERR_INVALID_INPUT: c_int = -1;
pub const DSROM_ERR_IO: c_int = -2;
pub const DSROM_ERR_PARSE: c_int = -3;
pub const DSROM_ERR_BLOWFISH_NEEDED: c_int = -4;
pub const DSROM_ERR_UNKNOWN: c_int = -99;

/// Converts a C string pointer to a PathBuf
/// 
/// # Safety
/// The pointer must be a valid null-terminated C string.
unsafe fn c_str_to_path(ptr: *const c_char) -> Option<PathBuf> {
    if ptr.is_null() {
        return None;
    }
    CStr::from_ptr(ptr).to_str().ok().map(PathBuf::from)
}

/// Extracts a ROM file to a directory.
#[no_mangle]
pub unsafe extern "C" fn dsrom_extract(rom_path: *const c_char, out_dir: *const c_char) -> c_int {
    let rom_path = match c_str_to_path(rom_path) {
        Some(p) => p,
        None => return DSROM_ERR_INVALID_INPUT,
    };
    let out_dir = match c_str_to_path(out_dir) {
        Some(p) => p,
        None => return DSROM_ERR_INVALID_INPUT,
    };

    let raw_rom = match raw::Rom::from_file(&rom_path) {
        Ok(r) => r,
        Err(_) => return DSROM_ERR_IO,
    };

    let rom = match Rom::extract(&raw_rom) {
        Ok(r) => r,
        Err(_) => return DSROM_ERR_PARSE,
    };

    match rom.save(&out_dir, None) {
        Ok(_) => DSROM_OK,
        Err(RomSaveError::BlowfishKeyNeeded) => DSROM_ERR_BLOWFISH_NEEDED,
        Err(_) => DSROM_ERR_IO,
    }
}

/// Builds a ROM from a config file.
#[no_mangle]
pub unsafe extern "C" fn dsrom_build(config_path: *const c_char, out_rom: *const c_char) -> c_int {
    let config_path = match c_str_to_path(config_path) {
        Some(p) => p,
        None => return DSROM_ERR_INVALID_INPUT,
    };
    let out_rom = match c_str_to_path(out_rom) {
        Some(p) => p,
        None => return DSROM_ERR_INVALID_INPUT,
    };

    let options = RomLoadOptions {
        key: None,
        compress: true,
        ..Default::default()
    };

    let rom = match Rom::load(&config_path, options) {
        Ok(r) => r,
        Err(RomSaveError::BlowfishKeyNeeded) => return DSROM_ERR_BLOWFISH_NEEDED,
        Err(_) => return DSROM_ERR_PARSE,
    };

    let raw_rom = match rom.build(None) {
        Ok(r) => r,
        Err(_) => return DSROM_ERR_PARSE,
    };

    match raw_rom.save(&out_rom) {
        Ok(_) => DSROM_OK,
        Err(_) => DSROM_ERR_IO,
    }
}

/// Compresses data using LZ77 algorithm.
#[no_mangle]
pub unsafe extern "C" fn dsrom_lz77_compress(
    input_ptr: *const u8,
    input_len: usize,
    start: usize,
    output_ptr: *mut *mut u8,
    output_len: *mut usize,
) -> c_int {
    if input_ptr.is_null() || output_ptr.is_null() || output_len.is_null() {
        return DSROM_ERR_INVALID_INPUT;
    }

    let input = std::slice::from_raw_parts(input_ptr, input_len);

    let compressed = match LZ77.compress(input, start) {
        Ok(data) => data,
        Err(_) => return DSROM_ERR_IO,
    };

    let len = compressed.len();
    let ptr = compressed.as_ptr() as *mut u8;
    std::mem::forget(compressed);

    *output_ptr = ptr;
    *output_len = len;

    DSROM_OK
}

/// Decompresses data using LZ77 algorithm.
#[no_mangle]
pub unsafe extern "C" fn dsrom_lz77_decompress(
    input_ptr: *const u8,
    input_len: usize,
    output_ptr: *mut *mut u8,
    output_len: *mut usize,
) -> c_int {
    if input_ptr.is_null() || output_ptr.is_null() || output_len.is_null() {
        return DSROM_ERR_INVALID_INPUT;
    }

    let input = std::slice::from_raw_parts(input_ptr, input_len);

    let decompressed = match LZ77.decompress(input) {
        Ok(data) => data,
        Err(_) => return DSROM_ERR_PARSE,
    };

    let len = decompressed.len();
    let ptr = decompressed.as_ptr() as *mut u8;
    std::mem::forget(decompressed);

    *output_ptr = ptr;
    *output_len = len;

    DSROM_OK
}

/// Frees a buffer allocated by dsrom_lz77_compress or dsrom_lz77_decompress.
#[no_mangle]
pub unsafe extern "C" fn dsrom_free_buffer(ptr: *mut u8, len: usize) {
    if !ptr.is_null() {
        let _ = Vec::from_raw_parts(ptr, len, len);
    }
}

/// Compresses a file using LZ77 algorithm (in-place).
#[no_mangle]
pub unsafe extern "C" fn dsrom_lz77_compress_file(file_path: *const c_char, start: usize) -> c_int {
    let path = match c_str_to_path(file_path) {
        Some(p) => p,
        None => return DSROM_ERR_INVALID_INPUT,
    };

    let input = match std::fs::read(&path) {
        Ok(data) => data,
        Err(_) => return DSROM_ERR_IO,
    };

    let compressed = match LZ77.compress(&input, start) {
        Ok(data) => data,
        Err(_) => return DSROM_ERR_IO,
    };

    match std::fs::write(&path, &*compressed) {
        Ok(_) => DSROM_OK,
        Err(_) => DSROM_ERR_IO,
    }
}

/// Decompresses a file using LZ77 algorithm (in-place).
#[no_mangle]
pub unsafe extern "C" fn dsrom_lz77_decompress_file(file_path: *const c_char) -> c_int {
    let path = match c_str_to_path(file_path) {
        Some(p) => p,
        None => return DSROM_ERR_INVALID_INPUT,
    };

    let input = match std::fs::read(&path) {
        Ok(data) => data,
        Err(_) => return DSROM_ERR_IO,
    };

    let decompressed = match LZ77.decompress(&input) {
        Ok(data) => data,
        Err(_) => return DSROM_ERR_PARSE,
    };

    match std::fs::write(&path, &*decompressed) {
        Ok(_) => DSROM_OK,
        Err(_) => DSROM_ERR_IO,
    }
}

/// Gets the last error message as a C string.
#[no_mangle]
pub extern "C" fn dsrom_last_error() -> *const c_char {
    std::ptr::null()
}

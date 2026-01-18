use sevenz_rust2::{
    ArchiveEntry, ArchiveReader, ArchiveWriter, EncoderMethod, Password, encoder_options::*,
};
use std::ffi::{CStr, c_char, c_void};
use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};
use std::ptr;
#[cfg(feature = "wasm")]
use wasm_bindgen::prelude::*;
fn c2s(p: *const c_char) -> Option<String> {
    if p.is_null() {
        return None;
    }
    unsafe { Some(CStr::from_ptr(p).to_string_lossy().into_owned()) }
}
fn do_decompress(ap: String, od: String, pw: Option<String>) -> i32 {
    let mut sz =
        match ArchiveReader::open(&ap, pw.as_deref().map(Password::from).unwrap_or_default()) {
            Ok(r) => r,
            Err(_) => return -1,
        };
    let out_dir = PathBuf::from(od);
    let res = sz.for_each_entries(|entry, reader| {
        let path = out_dir.join(entry.name());
        if entry.is_directory() {
            let _ = std::fs::create_dir_all(&path);
            return Ok(true);
        }
        if let Some(p) = path.parent() {
            let _ = std::fs::create_dir_all(p);
        }
        let mut f = BufWriter::with_capacity(256 * 1024, File::create(path)?);
        let mut buf = [0u8; 128 * 1024];
        while let Ok(n) = std::io::Read::read(reader, &mut buf) {
            if n == 0 {
                break;
            }
            f.write_all(&buf[..n])?;
        }
        f.flush()?;
        Ok(true)
    });
    match res {
        Ok(_) => 0,
        Err(_) => -1,
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn archive_writer_create(dp: *const c_char) -> *mut c_void {
    let d = if let Some(v) = c2s(dp) {
        v
    } else {
        return ptr::null_mut();
    };
    match File::create(&d).map(ArchiveWriter::new) {
        Ok(Ok(w)) => Box::into_raw(Box::new(w)) as *mut c_void,
        _ => ptr::null_mut(),
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn archive_writer_finish(w: *mut c_void) -> i32 {
    if w.is_null() {
        return -1;
    }
    let wb = unsafe { Box::from_raw(w as *mut ArchiveWriter<File>) };
    match wb.finish() {
        Ok(_) => 0,
        Err(_) => -1,
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn archive_writer_free(w: *mut c_void) {
    if !w.is_null() {
        unsafe { drop(Box::from_raw(w as *mut ArchiveWriter<File>)) };
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn archive_writer_push_source_path(w: *mut c_void, sp: *const c_char) -> i32 {
    let s = if let Some(v) = c2s(sp) { v } else { return -1 };
    let wr = unsafe { &mut *(w as *mut ArchiveWriter<File>) };
    let p = Path::new(&s);
    let files: Vec<_> = walkdir::WalkDir::new(p)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.path().is_file())
        .map(|e| e.into_path())
        .collect();
    for fp in files {
        let name = fp
            .strip_prefix(p.parent().unwrap_or(p))
            .unwrap_or(&fp)
            .to_string_lossy()
            .replace("\\", "/");
        let mut f = File::open(&fp).unwrap();
        let _ = wr.push_archive_entry(ArchiveEntry::from_path(&fp, name), Some(&mut f));
    }
    0
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn archive_writer_set_content_methods(
    w: *mut c_void,
    cfg_ptr: *const c_char,
) -> i32 {
    let cfg = if let Some(v) = c2s(cfg_ptr) {
        v
    } else {
        return -1;
    };
    let wr = unsafe { &mut *(w as *mut ArchiveWriter<File>) };
    let (mut lvl, mut mt, mut mds, mut pw) = (9u32, "LZMA2".to_string(), Vec::new(), String::new());
    for part in cfg.split('|').filter(|s| !s.is_empty()) {
        let kv: Vec<_> = part.split(':').collect();
        match kv[0] {
            "method" => {
                if kv.len() > 1 {
                    mt = kv[1].to_uppercase();
                }
                if kv.len() > 2 {
                    lvl = kv[2].parse().unwrap_or(9);
                }
            }
            "passwd" => {
                if kv.len() > 1 {
                    pw = kv[1].to_string();
                }
            }
            _ => {}
        }
    }
    if !pw.is_empty() {
        mds.push(AesEncoderOptions::new(Password::from(pw.as_str())).into());
    }
    let threads = std::thread::available_parallelism()
        .map(|n| n.get() as u32)
        .unwrap_or(1);
    mds.push(match mt.as_str() {
        "BROTLI" => BrotliOptions::from_quality_window(lvl, 22).into(),
        "BZIP2" => Bzip2Options::default().into(),
        "COPY" | "STORE" => EncoderMethod::COPY.into(),
        "DEFLATE" => DeflateOptions::from_level(lvl).into(),
        "LZ4" => Lz4Options::default().into(),
        "PPMD" => PpmdOptions::default().into(),
        "ZSTD" => EncoderMethod::ZSTD.into(),
        _ => Lzma2Options::from_level_mt(lvl, threads, 0).into(),
    });
    wr.set_content_methods(mds);
    0
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn decompress_file(ap: *const c_char, od: *const c_char) -> i32 {
    match (c2s(ap), c2s(od)) {
        (Some(a), Some(o)) => do_decompress(a, o, None),
        _ => -1,
    }
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn decompress_file_with_password(
    ap: *const c_char,
    od: *const c_char,
    pw: *const c_char,
) -> i32 {
    match (c2s(ap), c2s(od), c2s(pw)) {
        (Some(a), Some(o), Some(p)) => do_decompress(a, o, Some(p)),
        _ => -1,
    }
}
#[cfg(feature = "wasm")]
#[wasm_bindgen]
pub fn wasm_process(data: &[u8], pwd: Option<String>) -> Vec<u8> {
    let mut out = Vec::new();
    let _ = sevenz_rust2::decompress(
        &mut std::io::Cursor::new(data),
        &mut out,
        pwd.as_deref().map(Password::from).as_ref(),
    );
    out
}

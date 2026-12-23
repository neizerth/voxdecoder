#![cfg(test)]

use std::fs::{self, File};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

use sha2::{Digest, Sha256};
use tar::Builder;

pub fn sha256_file(path: &Path) -> String {
    let mut file = File::open(path).unwrap_or_else(|e| panic!("open {}: {e}", path.display()));
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = file
            .read(&mut buf)
            .unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    format!("{:x}", hasher.finalize())
}

pub fn write_bundle(dir: &Path) -> String {
    let archive = dir.join("gigaam-v3_e2e_ctc-safetensors.tar.zst");
    let mut tar = Builder::new(Vec::new());
    for (fname, bytes) in [
        ("model.safetensors", b"e2e-safetensors".as_slice()),
        (
            "model.json",
            br#"{"model_name":"v3_e2e_ctc","decoder":"ctc"}"#.as_slice(),
        ),
        ("tokenizer.model", b"tok".as_slice()),
    ] {
        let mut header = tar::Header::new_gnu();
        header.set_size(bytes.len() as u64);
        header.set_mode(0o644);
        header.set_cksum();
        tar.append_data(&mut header, fname, bytes)
            .unwrap_or_else(|e| panic!("tar append {fname}: {e}"));
    }
    let tar_bytes = tar
        .into_inner()
        .unwrap_or_else(|e| panic!("tar finish: {e}"));
    let compressed =
        zstd::encode_all(tar_bytes.as_slice(), 1).unwrap_or_else(|e| panic!("zstd encode: {e}"));
    fs::write(&archive, compressed).unwrap_or_else(|e| panic!("write {}: {e}", archive.display()));
    sha256_file(&archive)
}

pub fn serve_dir(dir: PathBuf) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap_or_else(|e| panic!("bind: {e}"));
    let addr = listener
        .local_addr()
        .unwrap_or_else(|e| panic!("local_addr: {e}"));
    thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else { continue };
            let mut buf = [0u8; 2048];
            let n = stream.read(&mut buf).unwrap_or(0);
            let req = String::from_utf8_lossy(&buf[..n]);
            let path = req
                .lines()
                .next()
                .and_then(|l| l.split_whitespace().nth(1))
                .unwrap_or("/");
            let file = dir.join(path.trim_start_matches('/'));
            if file.is_file() {
                let body =
                    fs::read(&file).unwrap_or_else(|e| panic!("read {}: {e}", file.display()));
                let header = format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(header.as_bytes());
                let _ = stream.write_all(&body);
            } else {
                let _ = stream.write_all(
                    b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                );
            }
        }
    });
    thread::sleep(Duration::from_millis(20));
    format!("http://{addr}")
}

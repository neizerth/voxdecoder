//! HTTP download of published SafeTensors bundles; optional `.ckpt` convert fallback.

use std::env;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};
use std::process::Command;

use flate2::read::GzDecoder;
use md5::{Digest, Md5};
use ruzstd::decoding::StreamingDecoder;
use sha2::Sha256;
use tar::Archive;

use super::{ModelPaths, WeightsError};
use crate::gigaam::catalog::{self, resolve_model_name};

pub type ProgressFn<'a> = dyn FnMut(u64, Option<u64>) + 'a;

#[derive(Debug)]
pub enum InstallOutcome {
    /// Converted SafeTensors already present under download_root.
    AlreadyPresent(PathBuf),
    /// Freshly installed from a published bundle or maintainer convert.
    Installed(PathBuf),
}

/// Install a catalog model: published bundle first, then maintainer convert.
pub fn install_model(
    download_root: &Path,
    model: &str,
    force: bool,
    mut on_progress: Option<&mut ProgressFn<'_>>,
) -> Result<InstallOutcome, WeightsError> {
    let name = resolve_model_name(model).to_string();
    if !catalog::is_catalog_name(&name) {
        return Err(WeightsError::DownloadNotImplemented(model.into()));
    }
    fs::create_dir_all(download_root)?;
    scrub_partial_downloads(download_root, &name);

    if force {
        let out_dir = download_root.join(&name);
        if out_dir.is_dir() {
            let _ = fs::remove_dir_all(&out_dir);
        }
        for flat in [
            download_root.join(format!("{name}.safetensors")),
            download_root.join(format!("{name}.json")),
        ] {
            let _ = fs::remove_file(flat);
        }
    } else if let Ok(paths) = super::resolve_converted(download_root, &name) {
        return Ok(InstallOutcome::AlreadyPresent(paths.safetensors));
    }

    match try_install_bundle(download_root, &name, &mut on_progress) {
        Ok(paths) => Ok(InstallOutcome::Installed(paths.safetensors)),
        Err(WeightsError::Checksum {
            path,
            expected,
            got,
        }) => Err(WeightsError::Checksum {
            path,
            expected,
            got,
        }),
        Err(bundle_err) => {
            if convert_environment_present() {
                return install_from_ckpt(download_root, &name, &mut on_progress);
            }
            let path = download_root.join(&name).join("model.safetensors");
            let _ = bundle_err;
            Err(WeightsError::MissingConverted { name, path })
        }
    }
}

/// Remove interrupted `{name}.tmp` leftovers under download_root.
pub fn scrub_partial_downloads(download_root: &Path, name: &str) {
    let tmp = download_root.join(format!("{name}.tmp"));
    if tmp.is_file() {
        let _ = fs::remove_file(&tmp);
    }
    let ckpt_tmp = download_root.join(format!("{name}.ckpt.tmp"));
    if ckpt_tmp.is_file() {
        let _ = fs::remove_file(&ckpt_tmp);
    }
    for suffix in ["tar.zst", "tar.gz"] {
        let bundle_tmp = download_root.join(format!("{name}.{suffix}.tmp"));
        if bundle_tmp.is_file() {
            let _ = fs::remove_file(&bundle_tmp);
        }
        let bundle = download_root.join(format!("{name}.{suffix}"));
        if bundle.is_file() {
            let _ = fs::remove_file(&bundle);
        }
    }
    let unpack_tmp = download_root.join(format!("{name}.unpack"));
    if unpack_tmp.is_dir() {
        let _ = fs::remove_dir_all(&unpack_tmp);
    }
}

fn try_install_bundle(
    download_root: &Path,
    name: &str,
    on_progress: &mut Option<&mut ProgressFn<'_>>,
) -> Result<ModelPaths, WeightsError> {
    match fetch_and_unpack_bundle(
        download_root,
        name,
        &catalog::bundle_url(name),
        "tar.zst",
        catalog::bundle_sha256(name),
        on_progress,
    ) {
        Ok(paths) => Ok(paths),
        Err(WeightsError::Checksum {
            path,
            expected,
            got,
        }) => Err(WeightsError::Checksum {
            path,
            expected,
            got,
        }),
        Err(_) => fetch_and_unpack_bundle(
            download_root,
            name,
            &catalog::bundle_url_gz(name),
            "tar.gz",
            catalog::bundle_sha256_gz(name),
            on_progress,
        ),
    }
}

fn fetch_and_unpack_bundle(
    download_root: &Path,
    name: &str,
    url: &str,
    suffix: &str,
    catalog_sha: Option<&str>,
    on_progress: &mut Option<&mut ProgressFn<'_>>,
) -> Result<ModelPaths, WeightsError> {
    let archive = download_root.join(format!("{name}.{suffix}"));
    download_file(url, &archive, on_progress)?;
    if let Some(expected) = expected_bundle_sha256(catalog_sha) {
        let got = file_sha256(&archive)?;
        if got != expected {
            let _ = fs::remove_file(&archive);
            return Err(WeightsError::Checksum {
                path: archive,
                expected,
                got,
            });
        }
    }
    let out_dir = download_root.join(name);
    let paths = unpack_bundle(&archive, &out_dir, name)?;
    let _ = fs::remove_file(&archive);
    Ok(paths)
}

fn expected_bundle_sha256(catalog_sha: Option<&str>) -> Option<String> {
    if let Ok(v) = env::var("VD_GIGAAM_WEIGHTS_SHA256") {
        let t = v.trim();
        if !t.is_empty() {
            return Some(t.to_ascii_lowercase());
        }
    }
    catalog_sha.map(str::to_ascii_lowercase)
}

fn unpack_bundle(archive: &Path, out_dir: &Path, name: &str) -> Result<ModelPaths, WeightsError> {
    let unpack_tmp = out_dir
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join(format!("{name}.unpack"));
    if unpack_tmp.is_dir() {
        fs::remove_dir_all(&unpack_tmp)?;
    }
    fs::create_dir_all(&unpack_tmp)?;

    let file = File::open(archive)?;
    let zstd = archive
        .file_name()
        .and_then(|s| s.to_str())
        .is_some_and(|n| n.ends_with(".tar.zst"));
    if zstd {
        let decoder =
            StreamingDecoder::new(file).map_err(|e| WeightsError::Unpack(e.to_string()))?;
        unpack_tar_entries(Archive::new(decoder), &unpack_tmp)?;
    } else {
        let decoder = GzDecoder::new(file);
        unpack_tar_entries(Archive::new(decoder), &unpack_tmp)?;
    }

    finish_unpack(&unpack_tmp, out_dir, name)
}

fn unpack_tar_entries<R: Read>(mut tar: Archive<R>, unpack_tmp: &Path) -> Result<(), WeightsError> {
    for entry in tar
        .entries()
        .map_err(|e| WeightsError::Unpack(e.to_string()))?
    {
        let mut entry = entry.map_err(|e| WeightsError::Unpack(e.to_string()))?;
        let path = entry
            .path()
            .map_err(|e| WeightsError::Unpack(e.to_string()))?
            .into_owned();
        if path.components().any(|c| matches!(c, Component::ParentDir)) {
            return Err(WeightsError::Unpack(format!(
                "refusing tar path {}",
                path.display()
            )));
        }
        let file_name = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_string();
        if !matches!(
            file_name.as_str(),
            "model.safetensors" | "model.json" | "tokenizer.model"
        ) {
            continue;
        }
        let dest = unpack_tmp.join(&file_name);
        entry
            .unpack(&dest)
            .map_err(|e| WeightsError::Unpack(e.to_string()))?;
    }
    Ok(())
}

fn finish_unpack(
    unpack_tmp: &Path,
    out_dir: &Path,
    name: &str,
) -> Result<ModelPaths, WeightsError> {
    let safetensors = unpack_tmp.join("model.safetensors");
    let card = unpack_tmp.join("model.json");
    if !safetensors.is_file() || !card.is_file() {
        let _ = fs::remove_dir_all(unpack_tmp);
        return Err(WeightsError::Unpack(
            "bundle missing model.safetensors or model.json".into(),
        ));
    }
    if catalog::needs_tokenizer(name) && !unpack_tmp.join("tokenizer.model").is_file() {
        let _ = fs::remove_dir_all(unpack_tmp);
        return Err(WeightsError::Unpack(
            "bundle missing tokenizer.model".into(),
        ));
    }

    if out_dir.is_dir() {
        fs::remove_dir_all(out_dir)?;
    }
    fs::rename(unpack_tmp, out_dir)?;
    Ok(ModelPaths {
        dir: out_dir.to_path_buf(),
        safetensors: out_dir.join("model.safetensors"),
        card: out_dir.join("model.json"),
    })
}

fn install_from_ckpt(
    download_root: &Path,
    name: &str,
    on_progress: &mut Option<&mut ProgressFn<'_>>,
) -> Result<InstallOutcome, WeightsError> {
    let managed_ckpt = download_root.join(format!("{name}.ckpt"));
    let ckpt_path = if managed_ckpt.is_file() {
        managed_ckpt.clone()
    } else if let Some(ext) = super::find_external_ckpt(name) {
        ext
    } else {
        let url = catalog::ckpt_url(name);
        download_file(&url, &managed_ckpt, on_progress)?;
        if let Some(expected) = catalog::ckpt_md5(name) {
            let got = file_md5(&managed_ckpt)?;
            if got != expected {
                let _ = fs::remove_file(&managed_ckpt);
                return Err(WeightsError::Checksum {
                    path: managed_ckpt,
                    expected: expected.into(),
                    got,
                });
            }
        }
        managed_ckpt.clone()
    };

    if catalog::needs_tokenizer(name) {
        let tok = download_root.join(format!("{name}_tokenizer.model"));
        if !tok.is_file() {
            let url = catalog::tokenizer_url(name);
            download_file(&url, &tok, on_progress)?;
        }
    }

    let out_dir = download_root.join(name);
    match try_convert(&ckpt_path, &out_dir) {
        Ok(paths) => Ok(InstallOutcome::Installed(paths.safetensors)),
        Err(_) => Err(WeightsError::MissingConverted {
            name: name.to_string(),
            path: out_dir.join("model.safetensors"),
        }),
    }
}

fn convert_environment_present() -> bool {
    let Some(script) = find_convert_script() else {
        return false;
    };
    let python = find_python(&script);
    Command::new(&python)
        .args(["-c", "import torch, safetensors, omegaconf"])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

fn download_file(
    url: &str,
    dest: &Path,
    on_progress: &mut Option<&mut ProgressFn<'_>>,
) -> Result<(), WeightsError> {
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = dest.with_extension("tmp");
    let _ = fs::remove_file(&tmp);
    let result = (|| {
        let response = ureq::get(url)
            .call()
            .map_err(|e| WeightsError::Download(format!("{url}: {e}")))?;
        let total = response
            .header("Content-Length")
            .and_then(|s| s.parse::<u64>().ok());
        let mut reader = response.into_reader();
        let mut file = File::create(&tmp)?;
        let mut buf = vec![0u8; 64 * 1024];
        let mut done = 0u64;
        loop {
            let n = reader
                .read(&mut buf)
                .map_err(|e| WeightsError::Download(e.to_string()))?;
            if n == 0 {
                break;
            }
            file.write_all(&buf[..n])?;
            done += n as u64;
            if let Some(cb) = on_progress.as_mut() {
                cb(done, total);
            }
        }
        file.flush()?;
        drop(file);
        fs::rename(&tmp, dest)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

fn file_md5(path: &Path) -> Result<String, WeightsError> {
    hash_file::<Md5>(path)
}

fn file_sha256(path: &Path) -> Result<String, WeightsError> {
    hash_file::<Sha256>(path)
}

fn hash_file<D: Digest>(path: &Path) -> Result<String, WeightsError> {
    let mut file = File::open(path)?;
    let mut hasher = D::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let digest = hasher.finalize();
    let mut hex = String::with_capacity(digest.len() * 2);
    for byte in digest {
        let _ = std::fmt::Write::write_fmt(&mut hex, format_args!("{byte:02x}"));
    }
    Ok(hex)
}

fn try_convert(ckpt: &Path, out_dir: &Path) -> Result<ModelPaths, WeightsError> {
    let script = find_convert_script().ok_or_else(|| {
        WeightsError::Convert(
            "convert_ckpt.py not found (set VD_GIGAAM_CONVERT_SCRIPT or use repo scripts/)".into(),
        )
    })?;
    let python = find_python(&script);
    fs::create_dir_all(out_dir)?;
    let output = Command::new(&python)
        .arg(&script)
        .arg(ckpt)
        .arg("-o")
        .arg(out_dir)
        .output()
        .map_err(|e| WeightsError::Convert(format!("spawn {python}: {e}")))?;
    if !output.status.success() {
        let err = String::from_utf8_lossy(&output.stderr);
        return Err(WeightsError::Convert(err.trim().to_string()));
    }
    let safetensors = out_dir.join("model.safetensors");
    let card = out_dir.join("model.json");
    if !safetensors.is_file() || !card.is_file() {
        return Err(WeightsError::Convert(
            "convert finished but model.safetensors/model.json missing".into(),
        ));
    }
    Ok(ModelPaths {
        dir: out_dir.to_path_buf(),
        safetensors,
        card,
    })
}

fn find_convert_script() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("VD_GIGAAM_CONVERT_SCRIPT") {
        let p = PathBuf::from(p);
        if p.is_file() {
            return Some(p);
        }
    }
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("scripts/convert_ckpt.py");
    if manifest.is_file() {
        return Some(manifest);
    }
    None
}

fn find_python(script: &Path) -> String {
    if let Ok(p) = std::env::var("VD_GIGAAM_PYTHON") {
        return p;
    }
    if let Some(dir) = script.parent() {
        let venv = dir.join(".venv/bin/python");
        if venv.is_file() {
            return venv.to_string_lossy().into_owned();
        }
        let venv_win = dir.join(".venv/Scripts/python.exe");
        if venv_win.is_file() {
            return venv_win.to_string_lossy().into_owned();
        }
    }
    "python3".into()
}

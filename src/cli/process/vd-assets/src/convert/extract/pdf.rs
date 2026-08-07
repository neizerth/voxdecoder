//! PDF text layer via `pdf-extract`.

use std::fs;
use std::path::Path;

pub fn extract(path: &Path) -> Result<String, String> {
    let bytes = fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    // `pdf-extract` panics on some CJK encodings (e.g. UniCNS-UTF16-H) instead of
    // returning Err — catch so one bad PDF cannot abort prepare-context / the Job.
    let prev_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        pdf_extract::extract_text_from_mem(&bytes)
    }));
    std::panic::set_hook(prev_hook);
    match outcome {
        Ok(Ok(text)) => Ok(text),
        Ok(Err(e)) => Err(format!("{}: {e}", path.display())),
        Err(_) => Err(format!(
            "{}: PDF text extract failed (unsupported encoding or corrupt PDF)",
            path.display()
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::NamedTempFile;

    #[test]
    fn garbage_pdf_returns_err_not_process_abort() {
        let mut f = NamedTempFile::new().unwrap();
        f.write_all(b"%PDF-1.4\nnot a real pdf body\n").unwrap();
        let err = extract(f.path()).unwrap_err();
        assert!(
            err.contains(f.path().file_name().unwrap().to_str().unwrap())
                || err.contains("PDF")
                || err.contains("pdf"),
            "unexpected err: {err}"
        );
    }
}


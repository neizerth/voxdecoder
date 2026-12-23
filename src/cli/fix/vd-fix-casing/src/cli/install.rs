//! `vd-fix-casing install`.

use crate::cli::{CliError, InstallArgs};
use crate::models::{self, InstallOutcome};
use crate::paths;
use crate::progress::{Progress, ProgressEvent, ProgressMode};

pub fn execute(args: InstallArgs) -> Result<(), CliError> {
    let root = paths::resolve_models_dir(args.download_root.clone());
    let mode = if args.quiet {
        ProgressMode::None
    } else {
        args.progress
            .map(ProgressMode::from)
            .unwrap_or(ProgressMode::Text)
    };
    let progress = Progress::new(mode);
    for model in install_models(&args)? {
        install_one(&root, &model, args.force, args.quiet, &progress)?;
    }
    Ok(())
}

fn install_models(args: &InstallArgs) -> Result<Vec<String>, CliError> {
    if args.all {
        return Ok(models::shipping_names()
            .into_iter()
            .map(str::to_string)
            .collect());
    }
    let Some(model) = args.model.as_deref() else {
        return Err(CliError::usage("install requires a model name or --all"));
    };
    Ok(vec![model.to_string()])
}

fn install_one(
    root: &std::path::Path,
    model: &str,
    force: bool,
    quiet: bool,
    progress: &Progress,
) -> Result<(), CliError> {
    let path_s = root.display().to_string();
    progress.emit(&ProgressEvent::Start {
        input: None,
        output: None,
        artifact_type: None,
        language: None,
        model: Some(model),
        device: None,
        path: Some(&path_s),
    });

    let mut last_pct = 0u8;
    let mut on_progress = |done: u64, total: Option<u64>| {
        let pct = match total {
            Some(t) if t > 0 => ((done * 100) / t) as u8,
            _ => 0,
        };
        if pct != last_pct {
            last_pct = pct;
            progress.emit(&ProgressEvent::phase_download(
                "downloading",
                pct,
                done,
                total,
            ));
        }
    };

    match models::install(root, model, force, Some(&mut on_progress)) {
        Ok(InstallOutcome::AlreadyPresent(path)) => {
            if !quiet {
                let _ = writeln_already(&path);
            }
            emit_done(progress, model, &path);
            Ok(())
        }
        Ok(InstallOutcome::Installed(path)) => {
            emit_done(progress, model, &path);
            Ok(())
        }
        Err(e) => {
            progress.emit(&ProgressEvent::Error {
                code: "download_failed",
                message: &e.to_string(),
            });
            Err(CliError::with_code(e.exit_code(), e.to_string()))
        }
    }
}

fn emit_done(progress: &Progress, model: &str, path: &std::path::Path) {
    let p = path.display().to_string();
    progress.emit(&ProgressEvent::Done {
        output: None,
        model: Some(model),
        path: Some(&p),
        duration_sec: None,
        char_count: None,
    });
}

fn writeln_already(path: &std::path::Path) -> std::io::Result<()> {
    use std::io::{self, Write};
    let mut err = io::stderr();
    writeln!(err, "already installed: {}", path.display())
}

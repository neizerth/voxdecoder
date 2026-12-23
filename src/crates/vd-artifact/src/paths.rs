//! Platform and project path helpers for VoxDecoder CLIs.

use std::env;
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use directories::ProjectDirs;

/// Process-env override for the global cache root (mirrors `vdctl`'s `VD_HOME`).
pub const ENV_HOME: &str = "VD_HOME";

/// Subdirectory of `$VD_HOME` holding the content-addressed Job cache (ADR 0017).
pub const CACHE_DIR_NAME: &str = "cache";

/// Default project assets directory name (dot-prefixed so it stays out of the way).
pub const DEFAULT_PROJECT_DIR_NAME: &str = ".voxdecoder";

/// Subdirectory under `.voxdecoder/` for Job intermediates (prepared media, transcripts, fixed text).
pub const DEFAULT_WORK_SUBDIR: &str = "work";

/// Process-env / project-env key for overriding the project assets directory.
pub const ENV_PROJECT_DIR: &str = "VD_PROJECT_DIR";

/// Config file path: `$ENV` if set, else `{config_dir}/config.toml` for `app`.
pub fn config_path(app: &str, env_var: &str) -> PathBuf {
    if let Ok(p) = env::var(env_var) {
        return PathBuf::from(p);
    }
    ProjectDirs::from("", "", app)
        .map(|d| d.config_dir().join("config.toml"))
        .unwrap_or_else(|| PathBuf::from(format!("{app}-config.toml")))
}

/// Cache subdirectory: `$ENV` if set, else `{cache_dir}/{subdir}` for `app`.
pub fn cache_dir(app: &str, env_var: &str, subdir: &str) -> PathBuf {
    if let Ok(p) = env::var(env_var) {
        return PathBuf::from(p);
    }
    ProjectDirs::from("", "", app)
        .map(|d| d.cache_dir().join(subdir))
        .unwrap_or_else(|| PathBuf::from(subdir))
}

/// Platform home (data root) — mirrors `vdctl::paths::home_dir()`: `$VD_HOME` if set,
/// else the OS `ProjectDirs` data dir for the `voxdecoder` app.
fn platform_home_dir() -> PathBuf {
    if let Ok(p) = env::var(ENV_HOME) {
        let t = p.trim();
        if !t.is_empty() {
            return PathBuf::from(t);
        }
    }
    ProjectDirs::from("", "", "voxdecoder")
        .map(|d| d.data_dir().to_path_buf())
        .unwrap_or_else(|| PathBuf::from(".voxdecoder"))
}

/// Mint a new Job run id: `job-{nanos:x}-{pid:x}`.
///
/// Shared by `vd-srv` (`JobRecord.id`, minted on submit) and local `vd-meeting`/`vd-pipeline`
/// CLI runs with no Runtime involved (minted before `resolve_job`) — both produce ids in the
/// same format (ADR 0017 Decision B). This id is a *run* identity (one per submit/attempt),
/// distinct from a [`content_hash_key`] or [`job_cache_dir`] cache key: retries of the same
/// meeting mint a fresh run id each time but are expected to be resumed against the same
/// cache key by the caller re-supplying it.
pub fn new_job_id() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let pid = std::process::id();
    format!("job-{nanos:x}-{pid:x}")
}

/// Global, content-addressed Job cache root: `$VD_HOME/cache` (ADR 0017).
///
/// Sibling to `$VD_HOME/models`, `$VD_HOME/skills`, `$VD_HOME/bundles` — the one platform-data
/// root every binary (Workspace or Installed) already agrees on. Nothing under this tree is
/// written next to user media / project files.
pub fn job_cache_root() -> PathBuf {
    platform_home_dir().join(CACHE_DIR_NAME)
}

/// Cache directory for a specific key: `$VD_HOME/cache/{key}`.
///
/// `key` is either a [`content_hash_key`] (single-input / audio Jobs) or a Job `job_id`
/// (multi-input / meeting Jobs) — see ADR 0017 Decision B.
pub fn job_cache_dir(key: &str) -> PathBuf {
    job_cache_root().join(key)
}

/// BLAKE3 content hash of a file, hex-encoded — the cache key for single-input Jobs.
///
/// Streams the file instead of reading it fully into memory: hashing cost is negligible
/// next to multi-minute ASR wall time, but multi-GB video inputs should not be loaded whole.
pub fn content_hash_key(path: &Path) -> io::Result<String> {
    let mut file = fs::File::open(path)?;
    let mut hasher = blake3::Hasher::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hasher.finalize().to_hex().to_string())
}

/// Temp sibling path for atomically producing `final_path`: `{parent}/{file_name}.tmp-{pid}`.
///
/// Callers (subprocess invocations, direct writers) write to this path, then call
/// [`finalize_atomic`] to make the result visible under `final_path`. A reader that only
/// ever looks at `final_path` never observes a partially written file — `rename()` is atomic
/// on the same filesystem, so a process crashing mid-write leaves only an orphaned `.tmp-*`
/// file, never a corrupt `final_path` a later resume could mistake for a completed step.
pub fn atomic_temp_path(final_path: &Path) -> PathBuf {
    let name = final_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("out");
    let parent = final_path.parent().unwrap_or_else(|| Path::new("."));
    parent.join(format!("{name}.tmp-{}", std::process::id()))
}

/// Make `tmp_path` visible as `final_path` (rename). Ensures `final_path`'s parent dir exists.
///
/// Only call this after `tmp_path` was fully written and closed — the rename itself is the
/// atomic step; this function does not flush or sync the file.
pub fn finalize_atomic(tmp_path: &Path, final_path: &Path) -> io::Result<()> {
    if let Some(parent) = final_path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::rename(tmp_path, final_path)
}

/// Resolve the project assets directory for writing (e.g. `vd-assets -o` default).
///
/// Priority:
/// 1. `$VD_PROJECT_DIR`
/// 2. `VD_PROJECT_DIR=` in `.voxdecoder/env` or `.env` (walk up from `start`)
/// 3. nearest `.voxdecoder/` directory walking up from `start`
/// 4. `{cwd}/.voxdecoder`
pub fn project_dir(start: &Path) -> PathBuf {
    if let Some(p) = resolve_project_dir(start) {
        return p;
    }
    env::current_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
        .join(DEFAULT_PROJECT_DIR_NAME)
}

/// Job intermediates for an input file: `{input_parent}/.voxdecoder/work`.
///
/// Keeps prepared media / transcripts / `.fixed` outputs out of the source folder.
/// Project assets (`md/`, `terms.yml`) stay in `.voxdecoder/` itself.
///
/// If `input` is already under `.voxdecoder/work/`, returns that work directory
/// (does not nest another `.voxdecoder/work`).
pub fn work_dir_for_input(input: &Path) -> PathBuf {
    let parent = input.parent().unwrap_or_else(|| Path::new("."));
    if is_work_dir(parent) {
        return parent.to_path_buf();
    }
    parent
        .join(DEFAULT_PROJECT_DIR_NAME)
        .join(DEFAULT_WORK_SUBDIR)
}

/// User-facing output folder: `{input_parent}/out`.
///
/// ADR 0022 Decision 2/11, widened by ADR 0023 Decision 2. Every stage of the
/// pipeline — prepared media, transcripts, each `fix-*` step's output, the
/// final `.raw.md` / `.ai.md` — lands here now, replacing the old hidden
/// global cache (`job_cache_dir`) as the default when no explicit output dir
/// is given.
///
/// If `input` is already inside an `out` folder (chained from an earlier
/// stage whose output already landed there), returns that same folder
/// instead of nesting another `out/out` — same idempotency guard as
/// [`work_dir_for_input`].
///
/// If `out` already exists as something other than a directory (a stray
/// file with that name, not our own folder), disambiguate with a numeric
/// suffix (`out-2`, `out-3`, ...) rather than colliding with it. Re-running
/// the same input reuses (overwrites into) an existing `out/` directory —
/// disambiguation is only for the stray-file collision case (ADR 0023
/// Decision 6), not for "already has a previous run's files."
pub fn out_dir_for_input(input: &Path) -> PathBuf {
    let parent = input.parent().unwrap_or_else(|| Path::new("."));
    out_dir_for_dir(parent)
}

/// Same as [`out_dir_for_input`], but takes the containing directory.
///
/// For callers with no single input file to derive a parent from (e.g. a
/// meeting job with several input tracks; the working directory is the
/// natural root instead).
pub fn out_dir_for_dir(parent: &Path) -> PathBuf {
    if is_out_dir(parent) {
        return parent.to_path_buf();
    }
    let base = parent.join("out");
    if !base.exists() || base.is_dir() {
        return base;
    }
    let mut n = 2;
    loop {
        let candidate = parent.join(format!("out-{n}"));
        if !candidate.exists() {
            return candidate;
        }
        n += 1;
    }
}

fn is_out_dir(path: &Path) -> bool {
    path.file_name().and_then(|s| s.to_str()) == Some("out")
}

fn is_work_dir(path: &Path) -> bool {
    path.file_name().and_then(|s| s.to_str()) == Some(DEFAULT_WORK_SUBDIR)
        && path
            .parent()
            .and_then(|p| p.file_name())
            .and_then(|s| s.to_str())
            == Some(DEFAULT_PROJECT_DIR_NAME)
}

/// Like [`project_dir`], but only when the directory already exists.
/// Used as the default `--context` / `--terms` for `vd-fix-*`.
pub fn project_dir_if_present(start: &Path) -> Option<PathBuf> {
    let p = resolve_project_dir(start)?;
    p.is_dir().then_some(p)
}

/// Every existing `.voxdecoder/` found by walking upward from `start`.
///
/// Walks from `start` (or its parent, if `start` is a file), closest first,
/// root last. Unlike [`project_dir_if_present`] this does not stop at the
/// first match — a repo checked out several levels below a shared team
/// `.voxdecoder/` should still pick up both, so glossaries/dictionaries
/// autodiscovered by name (see `*.dict.yaml`, ADR 0021) aren't silently
/// limited to whichever one is nearest. Honors `VD_PROJECT_DIR` the same way
/// [`resolve_project_dir`] does (returns just that one override, no walk).
pub fn project_dirs_upward(start: &Path) -> Vec<PathBuf> {
    if let Ok(p) = env::var(ENV_PROJECT_DIR) {
        let trimmed = p.trim();
        if !trimmed.is_empty() {
            return vec![PathBuf::from(trimmed)];
        }
    }

    let mut dir = if start.is_file() {
        start.parent().map(Path::to_path_buf)
    } else if start.as_os_str().is_empty() {
        env::current_dir().ok()
    } else {
        Some(start.to_path_buf())
    };
    // Canonicalize once so a symlinked cwd (e.g. macOS `/tmp` -> `/private/tmp`)
    // and an already-canonical path from `env::current_dir()` compare equal
    // when the two walks in `autodiscover_project_dirs` overlap.
    dir = dir.map(|d| fs::canonicalize(&d).unwrap_or(d));

    let mut out = Vec::new();
    while let Some(d) = dir {
        let candidate = d.join(DEFAULT_PROJECT_DIR_NAME);
        if candidate.is_dir() {
            out.push(candidate);
        }
        dir = d.parent().map(Path::to_path_buf);
    }
    out
}

/// Combined upward search from cwd and `input`'s directory.
///
/// Per ADR 0021: "process dir, its parents, AND the input file's folder".
/// Deduplicated, ordered root-to-leaf with the cwd chain first, so an
/// input-relative `.voxdecoder/` (more specific to the file being processed)
/// always wins on a same-key merge over a cwd-relative one.
pub fn autodiscover_project_dirs(input: &Path) -> Vec<PathBuf> {
    let cwd_chain = env::current_dir()
        .map(|c| project_dirs_upward(&c))
        .unwrap_or_default();
    let input_chain = project_dirs_upward(input);

    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for dir in cwd_chain
        .into_iter()
        .rev()
        .chain(input_chain.into_iter().rev())
    {
        if seen.insert(dir.clone()) {
            out.push(dir);
        }
    }
    out
}

fn resolve_project_dir(start: &Path) -> Option<PathBuf> {
    if let Ok(p) = env::var(ENV_PROJECT_DIR) {
        let trimmed = p.trim();
        if !trimmed.is_empty() {
            return Some(PathBuf::from(trimmed));
        }
    }

    let mut dir = if start.is_file() {
        start.parent().map(Path::to_path_buf)
    } else if start.as_os_str().is_empty() {
        env::current_dir().ok()
    } else {
        Some(start.to_path_buf())
    };

    while let Some(d) = dir {
        if let Some(from_env) = read_project_dir_key(&d.join(DEFAULT_PROJECT_DIR_NAME).join("env"))
            .or_else(|| read_project_dir_key(&d.join(".env")))
        {
            return Some(resolve_against(&d, &from_env));
        }
        let candidate = d.join(DEFAULT_PROJECT_DIR_NAME);
        if candidate.is_dir() {
            return Some(candidate);
        }
        dir = d.parent().map(Path::to_path_buf);
    }
    None
}

fn resolve_against(base: &Path, raw: &str) -> PathBuf {
    let p = PathBuf::from(raw);
    if p.is_absolute() {
        p
    } else {
        base.join(p)
    }
}

/// Read `VD_PROJECT_DIR=` from a simple env file (`KEY=VALUE`, `#` comments, optional `export`).
fn read_project_dir_key(path: &Path) -> Option<String> {
    let text = fs::read_to_string(path).ok()?;
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let line = line.strip_prefix("export ").unwrap_or(line).trim();
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        if key.trim() != ENV_PROJECT_DIR {
            continue;
        }
        let value = value.trim().trim_matches('"').trim_matches('\'').trim();
        if !value.is_empty() {
            return Some(value.to_string());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    static ENV_LOCK: Mutex<()> = Mutex::new(());

    #[test]
    fn finds_dot_voxdecoder_near_input() {
        let _g = ENV_LOCK.lock().unwrap();
        env::remove_var(ENV_PROJECT_DIR);
        let dir = tempfile::TempDir::new().unwrap();
        let assets = dir.path().join(DEFAULT_PROJECT_DIR_NAME);
        fs::create_dir(&assets).unwrap();
        let input = dir.path().join("meeting.txt");
        fs::write(&input, "x").unwrap();

        assert_eq!(
            project_dir_if_present(&input).as_deref(),
            Some(assets.as_path())
        );
    }

    #[test]
    fn env_file_overrides_default_name() {
        let _g = ENV_LOCK.lock().unwrap();
        env::remove_var(ENV_PROJECT_DIR);
        let dir = tempfile::TempDir::new().unwrap();
        let custom = dir.path().join("knowledge");
        fs::create_dir(&custom).unwrap();
        let dot = dir.path().join(DEFAULT_PROJECT_DIR_NAME);
        fs::create_dir(&dot).unwrap();
        fs::write(dot.join("env"), "VD_PROJECT_DIR=./knowledge\n").unwrap();
        let input = dir.path().join("a.txt");
        fs::write(&input, "x").unwrap();

        assert_eq!(
            project_dir_if_present(&input).as_deref(),
            Some(custom.as_path())
        );
    }

    #[test]
    fn project_dirs_upward_collects_every_ancestor_not_just_nearest() {
        let _g = ENV_LOCK.lock().unwrap();
        env::remove_var(ENV_PROJECT_DIR);
        let root = tempfile::TempDir::new().unwrap();
        let root_path = fs::canonicalize(root.path()).unwrap();
        let outer = root_path.join(DEFAULT_PROJECT_DIR_NAME);
        fs::create_dir(&outer).unwrap();
        let leaf = root_path.join("repo").join("sub");
        fs::create_dir_all(&leaf).unwrap();
        let inner = leaf.join(DEFAULT_PROJECT_DIR_NAME);
        fs::create_dir(&inner).unwrap();

        let found = project_dirs_upward(&leaf);
        assert_eq!(found, vec![inner, outer], "closest first, root last");
    }

    #[test]
    fn project_dirs_upward_empty_when_none_exist() {
        let _g = ENV_LOCK.lock().unwrap();
        env::remove_var(ENV_PROJECT_DIR);
        let dir = tempfile::TempDir::new().unwrap();
        let leaf = dir.path().join("a").join("b");
        fs::create_dir_all(&leaf).unwrap();
        assert!(project_dirs_upward(&leaf).is_empty());
    }

    #[test]
    fn autodiscover_dedupes_shared_ancestor_between_cwd_and_input() {
        let _g = ENV_LOCK.lock().unwrap();
        env::remove_var(ENV_PROJECT_DIR);
        let root = tempfile::TempDir::new().unwrap();
        let root_path = fs::canonicalize(root.path()).unwrap();
        let shared = root_path.join(DEFAULT_PROJECT_DIR_NAME);
        fs::create_dir(&shared).unwrap();
        let input = root_path.join("audio.mp3");
        fs::write(&input, "x").unwrap();

        let orig_cwd = env::current_dir().unwrap();
        env::set_current_dir(&root_path).unwrap();
        let found = autodiscover_project_dirs(&input);
        env::set_current_dir(orig_cwd).unwrap();

        assert_eq!(
            found.len(),
            1,
            "same .voxdecoder reached via both chains, kept once"
        );
    }

    #[test]
    fn autodiscover_input_specific_dir_comes_after_cwd_dir() {
        let _g = ENV_LOCK.lock().unwrap();
        env::remove_var(ENV_PROJECT_DIR);
        let root = tempfile::TempDir::new().unwrap();
        let root_path = fs::canonicalize(root.path()).unwrap();
        let cwd_ctx = root_path.join(DEFAULT_PROJECT_DIR_NAME);
        fs::create_dir(&cwd_ctx).unwrap();
        let input_dir = root_path.join("elsewhere");
        fs::create_dir(&input_dir).unwrap();
        let input_ctx = input_dir.join(DEFAULT_PROJECT_DIR_NAME);
        fs::create_dir(&input_ctx).unwrap();
        let input = input_dir.join("audio.mp3");
        fs::write(&input, "x").unwrap();

        let orig_cwd = env::current_dir().unwrap();
        env::set_current_dir(&root_path).unwrap();
        let found = autodiscover_project_dirs(&input);
        env::set_current_dir(orig_cwd).unwrap();

        assert_eq!(
            found,
            vec![cwd_ctx, input_ctx],
            "input-specific dir wins (loads last)"
        );
    }

    #[test]
    fn out_dir_is_sibling_out_folder() {
        let dir = tempfile::TempDir::new().unwrap();
        let input = dir.path().join("meeting.wav");
        assert_eq!(out_dir_for_input(&input), dir.path().join("out"));
    }

    #[test]
    fn out_dir_reuses_existing_directory() {
        let dir = tempfile::TempDir::new().unwrap();
        let input = dir.path().join("meeting.wav");
        fs::create_dir_all(dir.path().join("out")).unwrap();
        assert_eq!(out_dir_for_input(&input), dir.path().join("out"));
    }

    #[test]
    fn out_dir_disambiguates_when_a_stray_file_occupies_the_name() {
        let dir = tempfile::TempDir::new().unwrap();
        let input = dir.path().join("meeting.wav");
        fs::write(dir.path().join("out"), "not a directory").unwrap();
        assert_eq!(out_dir_for_input(&input), dir.path().join("out-2"));
    }

    #[test]
    fn out_dir_does_not_nest_when_input_already_lives_in_out() {
        let dir = tempfile::TempDir::new().unwrap();
        let out = dir.path().join("out");
        fs::create_dir_all(&out).unwrap();
        let chained_input = out.join("meeting.prepared.wav");
        assert_eq!(out_dir_for_input(&chained_input), out);
    }

    #[test]
    fn work_dir_is_under_dot_voxdecoder() {
        let dir = tempfile::TempDir::new().unwrap();
        let input = dir.path().join("meeting.ogg");
        fs::write(&input, "x").unwrap();
        assert_eq!(
            work_dir_for_input(&input),
            dir.path()
                .join(DEFAULT_PROJECT_DIR_NAME)
                .join(DEFAULT_WORK_SUBDIR)
        );
    }

    #[test]
    fn work_dir_does_not_nest() {
        let dir = tempfile::TempDir::new().unwrap();
        let work = dir
            .path()
            .join(DEFAULT_PROJECT_DIR_NAME)
            .join(DEFAULT_WORK_SUBDIR);
        fs::create_dir_all(&work).unwrap();
        let input = work.join("meeting.prepared.mp3");
        fs::write(&input, "x").unwrap();
        assert_eq!(work_dir_for_input(&input), work);
    }

    #[test]
    fn job_cache_root_honors_vd_home() {
        let _g = ENV_LOCK.lock().unwrap();
        let dir = tempfile::TempDir::new().unwrap();
        env::set_var(ENV_HOME, dir.path());
        assert_eq!(job_cache_root(), dir.path().join(CACHE_DIR_NAME));
        assert_eq!(
            job_cache_dir("abc123"),
            dir.path().join(CACHE_DIR_NAME).join("abc123")
        );
        env::remove_var(ENV_HOME);
    }

    #[test]
    fn content_hash_key_is_deterministic_and_content_sensitive() {
        let dir = tempfile::TempDir::new().unwrap();
        let a = dir.path().join("a.wav");
        let b = dir.path().join("b.wav");
        fs::write(&a, b"same bytes").unwrap();
        fs::write(&b, b"same bytes").unwrap();
        let different = dir.path().join("c.wav");
        fs::write(&different, b"different bytes").unwrap();

        let key_a = content_hash_key(&a).unwrap();
        let key_b = content_hash_key(&b).unwrap();
        let key_c = content_hash_key(&different).unwrap();

        assert_eq!(key_a, key_b, "identical content must hash identically");
        assert_ne!(key_a, key_c, "different content must not collide");
    }

    #[test]
    fn atomic_write_is_invisible_until_finalized() {
        let dir = tempfile::TempDir::new().unwrap();
        let final_path = dir.path().join("step").join("out.txt");
        let tmp_path = atomic_temp_path(&final_path);

        // Simulate a crashed writer: tmp exists, final does not.
        fs::create_dir_all(tmp_path.parent().unwrap()).unwrap();
        fs::write(&tmp_path, b"partial or complete, doesn't matter yet").unwrap();
        assert!(
            !final_path.exists(),
            "final path must not appear before finalize"
        );

        finalize_atomic(&tmp_path, &final_path).unwrap();
        assert!(final_path.exists());
        assert!(!tmp_path.exists(), "rename must remove the tmp sibling");
        assert_eq!(
            fs::read_to_string(&final_path).unwrap(),
            "partial or complete, doesn't matter yet"
        );
    }

    #[test]
    fn atomic_temp_path_is_a_sibling_with_pid_suffix() {
        let final_path = Path::new("/tmp/voxdecoder-test/meeting.prepared.wav");
        let tmp = atomic_temp_path(final_path);
        assert_eq!(tmp.parent(), final_path.parent());
        assert!(tmp
            .file_name()
            .unwrap()
            .to_str()
            .unwrap()
            .starts_with("meeting.prepared.wav.tmp-"));
    }

    /// Two *distinct* writers (simulated: two literal tmp sibling paths, mirroring what
    /// two different OS processes would get from `atomic_temp_path` since it keys on
    /// `std::process::id()`) race to finalize onto the same `final_path`. Threads within
    /// one test process share a pid, so `atomic_temp_path` alone can't produce two
    /// different paths here — the distinct suffixes are constructed directly instead.
    #[test]
    fn concurrent_atomic_writes_do_not_corrupt_final_file() {
        use std::sync::{Arc, Barrier};
        use std::thread;

        let dir = tempfile::TempDir::new().unwrap();
        let final_path = dir.path().join("output.txt");
        let parent = final_path.parent().unwrap();
        fs::create_dir_all(parent).unwrap();

        let barrier = Arc::new(Barrier::new(2));
        let mut handles = vec![];

        for writer_id in 0..2u32 {
            let barrier = Arc::clone(&barrier);
            let final_path = final_path.clone();
            // Distinct tmp sibling per writer, as two different processes would produce.
            let tmp_path = parent.join(format!("output.txt.tmp-{}", 90000 + writer_id));

            let handle = thread::spawn(move || {
                let content = format!("writer-{writer_id}\n");
                fs::write(&tmp_path, &content).unwrap();

                // Synchronize both writers to maximize the race window around rename().
                barrier.wait();

                finalize_atomic(&tmp_path, &final_path).ok();
            });
            handles.push(handle);
        }

        for handle in handles {
            handle.join().unwrap();
        }

        // Final file must exist and contain exactly one writer's complete content —
        // never a mix of both, never empty, never partially written.
        assert!(
            final_path.exists(),
            "final file must exist after concurrent writes"
        );
        let content = fs::read_to_string(&final_path).unwrap();
        assert!(
            content == "writer-0\n" || content == "writer-1\n",
            "final file must contain exactly one writer's full content, got: {content:?}"
        );

        // POSIX rename() atomically replaces an existing destination rather than failing,
        // so both writers' renames succeed in turn (whichever runs last wins the content)
        // and both source tmp siblings are consumed — none should remain.
        let remaining_tmp = fs::read_dir(parent)
            .unwrap()
            .filter_map(|e| {
                let path = e.ok()?.path();
                let name = path.file_name()?.to_str()?.to_string();
                name.contains(".tmp-").then_some(name)
            })
            .count();
        assert_eq!(
            remaining_tmp, 0,
            "both writers' tmp siblings must be consumed by rename(), none orphaned"
        );
    }

    /// Crash-safety: a writer that dies before calling `finalize_atomic` leaves only an
    /// orphaned `.tmp-{pid}` sibling — a reader watching only `final_path` never observes
    /// it, and never mistakes it for a completed step.
    #[test]
    fn crashed_writer_leaves_final_path_untouched() {
        let dir = tempfile::TempDir::new().unwrap();
        let final_path = dir.path().join("step").join("out.bin");
        let tmp_path = atomic_temp_path(&final_path);

        fs::create_dir_all(tmp_path.parent().unwrap()).unwrap();
        fs::write(&tmp_path, b"in-flight, writer crashed before finalize").unwrap();
        // Simulate the crash: never call finalize_atomic.

        assert!(
            !final_path.exists(),
            "final_path must stay invisible after a crashed writer"
        );
        assert!(
            tmp_path.exists(),
            "the orphaned tmp sibling must remain on disk"
        );
    }
}

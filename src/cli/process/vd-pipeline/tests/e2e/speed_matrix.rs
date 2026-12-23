//! Speed-factor matrix assertions for the experimental e2e run.

use std::fs;

use super::fixture;
use super::speed_factor::{run_one_factor, SpeedRun};

/// Absolute floor: sped audio may degrade ASR a bit vs pristine 1× full-pipeline e2e (0.75).
const MIN_COVERAGE: f64 = 0.60;
/// Relative drop vs 1× baseline (tighter below 2×, looser above).
const MAX_COVERAGE_DROP: f64 = 0.15;
/// Wall/ASR slack vs theoretical `baseline / factor`.
const SPEEDUP_SLACK: f64 = 1.25;
const SPEEDUP_SLACK_HIGH: f64 = 1.60;

fn accuracy_budget(
    factor: f64,
) -> (
    f64,  /* min_cov */
    f64,  /* max_drop */
    bool, /* hard */
) {
    if factor <= 2.0 + 1e-9 {
        (MIN_COVERAGE, MAX_COVERAGE_DROP, true)
    } else if factor <= 2.5 + 1e-9 {
        (0.55, 0.20, true)
    } else if factor <= 3.0 + 1e-9 {
        (0.50, 0.25, true)
    } else {
        // >3×: measure & warn — some clips cliff hard (hobby @3.5≈0.56, @4≈0.35).
        (0.25, 0.75, false)
    }
}

fn speedup_slack(factor: f64) -> f64 {
    if factor > 2.0 + 1e-9 {
        SPEEDUP_SLACK_HIGH
    } else {
        SPEEDUP_SLACK
    }
}

pub fn run_speed_matrix(
    models_root: &std::path::Path,
    stem: &str,
    audio_rel: &str,
    expected_rel: &str,
    factors: &[f64],
) {
    let audio_src = fixture(audio_rel);
    let expected_src = fixture(expected_rel);
    assert!(audio_src.is_file(), "missing {}", audio_src.display());
    assert!(expected_src.is_file(), "missing {}", expected_src.display());
    let expected = fs::read_to_string(&expected_src).unwrap();

    eprintln!("=== speed experiment: {stem} ===");
    let mut runs = Vec::with_capacity(factors.len());
    for &factor in factors {
        let run = run_one_factor(models_root, stem, &audio_src, &expected, factor);
        eprintln!(
            "  factor={factor:.2}  total_ms={:>8}  transcribe_ms={:>8}  coverage={:.3}",
            run.total_ms,
            run.transcribe_ms
                .map(|v| v.to_string())
                .unwrap_or_else(|| "-".into()),
            run.coverage
        );
        runs.push(run);
    }

    let baseline = runs
        .iter()
        .find(|r| (r.factor - 1.0).abs() < f64::EPSILON)
        .expect("1.0 baseline");

    assert!(
        baseline.coverage >= MIN_COVERAGE,
        "{stem} @1.0: coverage {:.3} < {MIN_COVERAGE}",
        baseline.coverage
    );

    for run in &runs {
        assert_speed_run(stem, baseline, run);
    }
}

fn assert_speed_run(stem: &str, baseline: &SpeedRun, run: &SpeedRun) {
    if (run.factor - 1.0).abs() < f64::EPSILON {
        return;
    }

    let (min_cov, max_drop, hard_acc) = accuracy_budget(run.factor);
    let slack = speedup_slack(run.factor);

    let drop = baseline.coverage - run.coverage;
    if drop > MAX_COVERAGE_DROP {
        eprintln!(
            "  note: @{:.2} coverage {:.3} drops {drop:.3} vs baseline {:.3} (budget max_drop={max_drop}, hard={hard_acc})",
            run.factor, run.coverage, baseline.coverage
        );
    }

    if hard_acc {
        assert!(
            run.coverage >= min_cov,
            "{stem} @{:.2}: coverage {:.3} < {min_cov}\n(baseline 1.0 was {:.3})",
            run.factor,
            run.coverage,
            baseline.coverage
        );
        assert!(
            run.coverage + max_drop >= baseline.coverage,
            "{stem} @{:.2}: coverage {:.3} dropped > {max_drop} vs baseline {:.3}",
            run.factor,
            run.coverage,
            baseline.coverage
        );
    } else {
        assert!(
            run.coverage >= min_cov,
            "{stem} @{:.2}: coverage {:.3} < soft floor {min_cov}",
            run.factor,
            run.coverage
        );
        if drop > max_drop {
            eprintln!(
                "  WARN: @{:.2} coverage cliff {:.3} (drop {drop:.3}); speed still asserted",
                run.factor, run.coverage
            );
        }
    }

    let max_allowed = (baseline.total_ms as f64) * slack / run.factor;
    assert!(
        (run.total_ms as f64) < max_allowed,
        "{stem} @{:.2}: total_ms {} not faster enough vs 1.0 baseline {} (allowed < {max_allowed:.0})",
        run.factor,
        run.total_ms,
        baseline.total_ms
    );

    if let (Some(base_asr), Some(run_asr)) = (baseline.transcribe_ms, run.transcribe_ms) {
        let asr_allowed = (base_asr as f64) * slack / run.factor;
        assert!(
            (run_asr as f64) < asr_allowed,
            "{stem} @{:.2}: transcribe_ms {run_asr} not faster enough vs baseline {base_asr} (allowed < {asr_allowed:.0})",
            run.factor
        );
    }
}

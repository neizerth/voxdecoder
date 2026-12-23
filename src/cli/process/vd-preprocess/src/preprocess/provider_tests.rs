use super::*;
use crate::preprocess::ffmpeg_args::atempo_filtergraph;
use std::collections::BTreeMap;
use std::path::Path;

fn speed_filter(factor: f64) -> FilterSpec {
    let mut params = BTreeMap::new();
    params.insert("factor".into(), serde_json::json!(factor));
    FilterSpec {
        operation: "speed".into(),
        provider: "ffmpeg".into(),
        params,
    }
}

#[test]
fn atempo_within_single_stage() {
    assert_eq!(atempo_filtergraph(1.25).unwrap(), "atempo=1.25");
    assert_eq!(atempo_filtergraph(2.0).unwrap(), "atempo=2");
}

#[test]
fn atempo_chains_above_2() {
    assert_eq!(atempo_filtergraph(4.0).unwrap(), "atempo=2,atempo=2");
    assert_eq!(atempo_filtergraph(3.0).unwrap(), "atempo=2,atempo=1.5");
    assert_eq!(atempo_filtergraph(2.5).unwrap(), "atempo=2,atempo=1.25");
}

#[test]
fn atempo_rejects_out_of_range() {
    assert!(atempo_filtergraph(0.1).is_err());
    assert!(atempo_filtergraph(4.1).is_err());
}

#[test]
fn ffmpeg_argv_embeds_chained_atempo() {
    let argv = ffmpeg_argv_for_plan(
        &speed_filter(3.5),
        Path::new("in.wav"),
        Path::new("out.wav"),
    )
    .unwrap();
    let af = argv
        .windows(2)
        .find(|w| w[0] == "-af")
        .map(|w| w[1].as_str())
        .unwrap();
    assert_eq!(af, "atempo=2,atempo=1.75");
}

#[test]
fn compact_tool_output_keeps_tail_error() {
    let raw = "\
ffmpeg version 8.0 Copyright (c) 2000-2025\n\
  built with Apple clang\n\
size=     768KiB time=00:02:13.16 bitrate=  47.2kbits/s speed= 264x\r\
size=    1536KiB time=00:04:27.87 bitrate=  47.0kbits/s speed= 265x\r\
[in#0 @ 0x1] Error opening input: No such file or directory\n\
Error opening input file /tmp/.vd-preprocess-3-trim-silence.tmp.mp3.\n\
Error opening input files: No such file or directory\n";
    let out = compact_tool_output(raw);
    assert!(out.contains("No such file or directory"));
    assert!(out.contains("trim-silence"));
    assert!(!out.contains("ffmpeg version"));
    assert!(!out.contains("size="));
    assert!(out.len() < 800);
}

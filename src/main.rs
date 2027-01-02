#![forbid(unsafe_code)]

//! sigmaos-io-uring — ring protocol CLI.
//!
//!   create --sq N --cq M            describe/create a ring (sizes pow2)
//!   demo --sq N --cq M [--ops N] [--json]
//!       deterministic workload: push ops → kernel_consume → complete
//!       oldest → drain CQEs; prints stats
//!
//! Exercises the real ring model end-to-end.

use sigmaos_io_uring_lib::ring::{IoUring, OpCode, RingParams};
use std::env;
use std::process::ExitCode;

const USAGE: &str = "\
sigmaos-io-uring — io_uring SQ/CQ ring model

USAGE:
    sigmaos-io-uring <command> [options]

COMMANDS:
    create --sq N --cq M
    demo --sq N --cq M [--ops N] [--json]

SQ/CQ sizes must be powers of two in 1..=4096.";

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("create") => cmd_create(&args[1..]),
        Some("demo") => cmd_demo(&args[1..]),
        Some("-h") | Some("--help") | Some("help") | None => {
            println!("{USAGE}");
            ExitCode::SUCCESS
        }
        Some(other) => {
            eprintln!("unknown command: {other}\n\n{USAGE}");
            ExitCode::from(2)
        }
    }
}

fn opt(args: &[String], key: &str) -> Option<String> {
    args.windows(2).find(|w| w[0] == key).map(|w| w[1].clone())
}

fn has(args: &[String], key: &str) -> bool {
    args.iter().any(|a| a == key)
}

fn parse_size(args: &[String], key: &str, default: usize) -> Result<usize, String> {
    match opt(args, key) {
        Some(v) => v.parse().map_err(|_| format!("bad {key}: {v}")),
        None => Ok(default),
    }
}

fn make_ring(args: &[String]) -> Result<IoUring, String> {
    let sq = parse_size(args, "--sq", 8)?;
    let cq = parse_size(args, "--cq", 16)?;
    IoUring::new(&RingParams {
        sq_entries: sq,
        cq_entries: cq,
    })
    .map_err(|e| e.to_string())
}

fn cmd_create(args: &[String]) -> ExitCode {
    match make_ring(args) {
        Ok(r) => {
            let s = r.stats();
            println!(
                "ring ok: sq={} cq={} (pending={} inflight={} ready={})",
                s.sq_entries, s.cq_entries, s.pending, s.inflight, s.ready
            );
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::from(2)
        }
    }
}

fn cmd_demo(args: &[String]) -> ExitCode {
    let ops = match parse_size(args, "--ops", 6) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(2);
        }
    };
    let json = has(args, "--json");
    let mut r = match make_ring(args) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(2);
        }
    };
    let ops_n = ops.min(r.sq_entries());
    // Push ops, consume, complete, drain.
    for i in 0..ops_n as u64 {
        let op = match i % 4 {
            0 => OpCode::Read,
            1 => OpCode::Write,
            2 => OpCode::Openat,
            _ => OpCode::Close,
        };
        if let Err(e) = r.submit_op(op, i + 1, i as i64, 4096) {
            eprintln!("error: push {i}: {e}");
            return ExitCode::from(2);
        }
    }
    let consumed = r.kernel_consume();
    let completed = match r.complete_oldest(consumed, |s| s.len_flags as i32) {
        Ok(n) => n,
        Err(e) => {
            eprintln!("error: complete: {e}");
            return ExitCode::from(2);
        }
    };
    let cqes = r.drain_cqes();
    let all_match = cqes
        .iter()
        .enumerate()
        .all(|(i, c)| c.user_data == i as u64 + 1);
    let s = r.stats();
    if json {
        println!(
            "{}",
            serde_json::json!({
                "ops": ops_n, "consumed": consumed, "completed": completed,
                "cqes": cqes.len(), "all_user_data_matched": all_match,
                "inflight": s.inflight, "ready": s.ready,
            })
        );
    } else {
        println!(
            "ops={ops_n} consumed={consumed} completed={completed} cqes={} matched={all_match} inflight={} ready={}",
            cqes.len(), s.inflight, s.ready
        );
    }
    if all_match && completed == consumed {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

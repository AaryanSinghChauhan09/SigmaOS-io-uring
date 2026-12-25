# SigmaOS-io-uring — Status

> **Last Inspected:** 2026-12-25 | **Component ID:** `sigmaos-io-uring` | **License:** `GPL-3.0-or-later`

## 1. Current Working Status

- **Description:** Linux io_uring async I/O — submission/completion rings, registered buffers/files, opcode interface
- **Working State**: Scaffold — ring model WIP; not yet CLI-verified end-to-end
- **Declared Maturity**: Scaffold
- **Test Evidence**: compiles; AAA unit tests in progress
- **Next Milestone**: SQ/CQ ring lifecycle, opcode submit/complete path, registered buffers, CLI surface
- **CI Workflows**: scaffold workflows present; candidate for `cargo test` matrix
- **Git State**: Local commits; GitHub repo creation pending (rate limit)

## 2. What's implemented

Scaffold repository onboarded to fleet standard; ring model in progress.

## 3. Architecture

`ring` module in progress; mechanism only — kernel io_uring interaction behind a safe interface.

## 4. Honest limits

No kernel io_uring syscalls wired yet; no CLI.

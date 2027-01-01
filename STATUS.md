# SigmaOS-io-uring — Status

> **Last Inspected:** 2026-12-25 | **Component ID:** `sigmaos-io-uring` | **License:** `GPL-3.0-or-later`

## 1. Current Working Status

- **Description:** io_uring SQ/CQ ring protocol model — submission/completion queue bookkeeping
- **Working State**: Working — CLI verified end-to-end
- **Declared Maturity**: Beta
- **Test Evidence**: 8 tests green (size validation pow2/1..=4096, push→consume→complete→pop roundtrip, SQ full counting pending+inflight, CQ full, completion mismatch, out-of-order completion, complete_oldest fn, counter wraparound); e2e: `create` validates params, `demo` pushes N ops → kernel_consume → complete_oldest → drain_cqes with all user_data matched, ops clamped to sq capacity.
- **Next Milestone**: opcode→real-operation backend mapping, registered buffers/files model, poll/timeout semantics, multishot requests
- **CI Workflows**: scaffold workflows present; candidate for `cargo test` matrix
- **Git State**: Local commit; GitHub repo creation pending (rate limit)

## 2. What's implemented

`ring` (IoUring: sq_pending/sq_inflight/cq_ready queues + head/tail counters; Sqe/Cqe/OpCode/RingParams/RingStats serde types; push_sqe, submit_op, kernel_consume, complete, complete_oldest, pop_cqe, drain_cqes, stats) · CLI `create`/`demo` with `--json`.

## 3. Architecture

Single mechanism-only module; no unsafe, no kernel dependency — pure protocol bookkeeping, deterministic for tests and component reasoning.

## 4. Honest limits & scope split

No kernel io_uring, no fds/buffers/personality — SQE opcodes are data, not executed. Real I/O backends are a future layer. Distinct from `SigmaOS-async-io`/runtime components which own executors; this owns the ring protocol model.

<!-- sigmaos-whats-next:begin -->

## What's next

- **Declared maturity:** `Beta`
- **Next milestone:** opcode backend mapping, registered buffers, poll/timeout semantics, multishot
- **Test evidence:** 8 tests green; CLI e2e verified (demo ops→consume→complete→drain with user_data matching; bad sizes rejected)
- Declared next milestone: opcode backend mapping, registered buffers, poll/timeout semantics, multishot
- Harden edge cases, extend differential tests against the reference behavior, and wire the component into the ISO image / dependent suites.
- Agent entry points: `AGENTS.md` (rules), `STATUS.md` (current state + fleet connections), `COMPONENT.toml` (contract), `wiki/` (full docs).

<!-- sigmaos-whats-next:end -->

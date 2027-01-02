# SigmaOS-io-uring

io_uring SQ/CQ ring protocol model: SQE/CQE queues, power-of-two rings, overflow and completion-matching semantics

**Status:** Beta · stability `beta` · rust · GPL-3.0-or-later

## Component Contract

- **Provides:** `io-uring-model`, `async-io-protocol`
- **Depends on:** none declared
- **Test evidence:** `8 tests green; CLI e2e verified (demo ops→consume→complete→drain with user_data matching; bad sizes rejected)`
- **Next milestone:** opcode backend mapping, registered buffers, poll/timeout semantics, multishot

## Modules

- `ring`

## Overview

io_uring SQ/CQ ring protocol model for SigmaOS — faithful
userspace-side bookkeeping of the Linux io_uring submission and
completion queue protocol.

- **Category:** System Services
- **Engine:** io-uring
- **Tier:** 2
- **Language:** Rust
- **Provides:** ring protocol model

## What it does

- **SQ/CQ rings** — `IoUring` tracks pending SQEs, in-flight SQEs,
  and ready CQEs with kernel-side head/tail counters (power-of-two
  sizes, wraparound).
- **SQE/CQE model** — `Sqe { opcode, user_data, arg, len_flags }` and
  `Cqe { user_data, res, flags }`; 9 opcodes (`read`, `write`,
  `openat`, `close`, `poll_add`, `send`, `recv`, `fsync`, `timeout`,
  `custom`).
- **Protocol semantics** — `push_sqe`/`submit_op` queue submissions
  (`SqFull` at capacity counting pending+inflight), `kernel_consume`
  simulates kernel pickup, `complete`/`complete_oldest` produce CQEs
  with `user_data` matching (`CompletionMismatch` on unknown data,
  `CqFull` on overflow), `pop_cqe`/`drain_cqes` consume completions.
- Out-of-order completion supported, matching real io_uring.

## CLI

```sh
sigmaos-io-uring create --sq 8 --cq 16        # validate ring params
sigmaos-io-uring demo --sq 8 --cq 16 --ops 6 --json
    # push → consume → complete → drain; verifies user_data matching
```

## Honest limits

Protocol model only — **no kernel io_uring**, no fds, no registered
buffers/files, no personalities, no real async I/O. It exists so
SigmaOS components can reason about ring ordering/overflow/matching
deterministically; a backend maps SQE opcodes onto real operations.

## Build & Test

```sh
cargo build
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

Part of the [SigmaOS](https://github.com/AaryanSinghChauhan09/SigmaOS)
multi-repository component ecosystem.

## License

GPL-3.0-or-later — see [LICENSE](../LICENSE).

## See Also

- [SigmaOS](https://github.com/AaryanSinghChauhan09/SigmaOS) — fleet connector & registry
- [SigmaOS-meta](https://github.com/AaryanSinghChauhan09/SigmaOS-meta) — fleet status & agent guide
- [SigmaOS-ISO](https://github.com/AaryanSinghChauhan09/SigmaOS-ISO) — bootable images + installers

## Links

- [Repository](https://github.com/AaryanSinghChauhan09/SigmaOS-io-uring)
- [README](../README.md) · [AGENTS](../AGENTS.md) · [COMPONENT.toml](../COMPONENT.toml)
- [SigmaOS Fleet Registry](https://github.com/AaryanSinghChauhan09/SigmaOS)
- [SigmaOS Documentation](https://github.com/AaryanSinghChauhan09/SigmaOS/wiki)

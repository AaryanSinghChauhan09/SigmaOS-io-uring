//! SigmaOS-io-uring — io_uring SQ/CQ ring protocol model.
//!
//! [`ring`] models the Linux io_uring submission/completion queue
//! protocol: SQEs queued by userspace, consumed kernel-side,
//! completions returned as CQEs with `user_data` matching. Ring sizes
//! must be powers of two; SQ/CQ overflow and completion mismatches are
//! explicit errors.
//!
//! Protocol model only — no kernel io_uring, fds, or registered
//! buffers. Deterministic and testable; real backends can map SQE
//! opcodes onto actual syscalls.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod ring;

pub use ring::{Cqe, IoUring, OpCode, RingError, RingParams, RingResult, RingStats, Sqe};

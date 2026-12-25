//! io_uring ring model — submission/completion queue bookkeeping.
//!
//! Faithful userspace model of the Linux io_uring SQ/CQ protocol:
//! - SQEs are written by userspace into the submission queue and the
//!   tail is advanced; the kernel consumes entries between head and
//!   tail.
//! - Completions arrive on the CQ ring as CQEs carrying `user_data`
//!   and a result code.
//!
//! This crate models the ring *protocol* only — no kernel io_uring,
//! no file descriptors, no registered buffers. It exists so SigmaOS
//! components can reason about ordering, overflow, and completion
//! matching deterministically (and test against it).

use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

/// Errors from ring operations.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RingError {
    /// SQ is full — cannot accept another SQE.
    #[error("submission queue full ({0} entries)")]
    SqFull(usize),
    /// CQ is full — cannot accept another CQE.
    #[error("completion queue full ({0} entries)")]
    CqFull(usize),
    /// Ring size must be a power of two within [1, 4096].
    #[error("invalid ring size {0} (need power of two in 1..=4096)")]
    BadSize(usize),
    /// No SQEs pending submission.
    #[error("no pending submissions")]
    Empty,
    /// Completion for unknown/already-completed user_data.
    #[error("completion mismatch for user_data {0}")]
    CompletionMismatch(u64),
}

/// Result alias for ring operations.
pub type RingResult<T> = Result<T, RingError>;

/// SQE opcode — the operation type an SQE requests.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OpCode {
    /// Read from a file into a buffer.
    Read,
    /// Write a buffer to a file.
    Write,
    /// Open a path.
    Openat,
    /// Close an fd.
    Close,
    /// Poll for readiness.
    PollAdd,
    /// Send a message on a socket.
    Send,
    /// Receive a message on a socket.
    Recv,
    /// Filesystem sync.
    Fsync,
    /// Timeout.
    Timeout,
    /// Custom/userspace opcode.
    Custom(u16),
}

/// A submission queue entry.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Sqe {
    /// Operation requested.
    pub opcode: OpCode,
    /// Opaque user data echoed back in the CQE.
    pub user_data: u64,
    /// Operation-specific argument (fd, offset, etc.).
    pub arg: i64,
    /// Operation-specific length/flags packed value.
    pub len_flags: u32,
}

/// A completion queue entry.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Cqe {
    /// `user_data` from the originating SQE.
    pub user_data: u64,
    /// Result code: >=0 bytes transferred, <0 negated errno.
    pub res: i32,
    /// Completion flags (e.g. notification bit).
    pub flags: u32,
}

/// Ring configuration: queue sizes must be powers of two.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RingParams {
    /// Submission queue entries (kernel side).
    pub sq_entries: usize,
    /// Completion queue entries.
    pub cq_entries: usize,
}

impl RingParams {
    /// Default 8/16 entries — matches typical small-ring setups.
    pub fn default_small() -> Self {
        Self {
            sq_entries: 8,
            cq_entries: 16,
        }
    }
}

/// An io_uring instance: SQ + CQ ring state.
#[derive(Debug)]
pub struct IoUring {
    /// SQ capacity.
    sq_entries: usize,
    /// CQ capacity.
    cq_entries: usize,
    /// Pending SQEs awaiting kernel consumption, in order.
    sq_pending: VecDeque<Sqe>,
    /// In-flight SQEs (submitted, awaiting completion).
    sq_inflight: VecDeque<Sqe>,
    /// Completed CQEs awaiting userspace consumption.
    cq_ready: VecDeque<Cqe>,
    /// Kernel-side SQ head (entries consumed).
    sq_head: usize,
    /// Kernel-side SQ tail mirror (entries published).
    sq_tail: usize,
    /// Userspace CQ head (entries consumed).
    cq_head: usize,
    /// CQ tail (entries produced).
    cq_tail: usize,
}

impl IoUring {
    /// Create a ring; sizes must be powers of two in 1..=4096.
    pub fn new(params: &RingParams) -> RingResult<Self> {
        for &n in &[params.sq_entries, params.cq_entries] {
            if n == 0 || n > 4096 || !n.is_power_of_two() {
                return Err(RingError::BadSize(n));
            }
        }
        Ok(Self {
            sq_entries: params.sq_entries,
            cq_entries: params.cq_entries,
            sq_pending: VecDeque::with_capacity(params.sq_entries),
            sq_inflight: VecDeque::with_capacity(params.sq_entries),
            cq_ready: VecDeque::with_capacity(params.cq_entries),
            sq_head: 0,
            sq_tail: 0,
            cq_head: 0,
            cq_tail: 0,
        })
    }

    /// SQ capacity.
    pub fn sq_entries(&self) -> usize {
        self.sq_entries
    }

    /// CQ capacity.
    pub fn cq_entries(&self) -> usize {
        self.cq_entries
    }

    /// Pending (not yet submitted) SQEs.
    pub fn pending(&self) -> usize {
        self.sq_pending.len()
    }

    /// In-flight SQEs.
    pub fn inflight(&self) -> usize {
        self.sq_inflight.len()
    }

    /// Ready CQEs.
    pub fn ready(&self) -> usize {
        self.cq_ready.len()
    }

    /// Queue an SQE. Fails with `SqFull` when pending+inflight reach
    /// capacity (mirrors real ring wraparound semantics).
    pub fn push_sqe(&mut self, sqe: Sqe) -> RingResult<()> {
        if self.sq_pending.len() + self.sq_inflight.len() >= self.sq_entries {
            return Err(RingError::SqFull(self.sq_entries));
        }
        self.sq_pending.push_back(sqe);
        Ok(())
    }

    /// Convenience: build and queue an SQE.
    pub fn submit_op(
        &mut self,
        opcode: OpCode,
        user_data: u64,
        arg: i64,
        len_flags: u32,
    ) -> RingResult<()> {
        self.push_sqe(Sqe {
            opcode,
            user_data,
            arg,
            len_flags,
        })
    }

    /// "Kernel consumes" all pending SQEs: moves them to in-flight and
    /// advances sq_head/sq_tail. Returns count consumed.
    pub fn kernel_consume(&mut self) -> usize {
        let n = self.sq_pending.len();
        for _ in 0..n {
            if let Some(s) = self.sq_pending.pop_front() {
                self.sq_inflight.push_back(s);
            }
        }
        self.sq_head = self.sq_tail;
        self.sq_tail = (self.sq_tail + n) % self.sq_entries.max(1);
        n
    }

    /// Simulate kernel completion of the oldest in-flight SQE(s).
    /// `results` maps user_data → res; each entry produces a CQE.
    /// Returns number of CQEs produced.
    pub fn complete(&mut self, results: &[(u64, i32)]) -> RingResult<usize> {
        let mut produced = 0;
        for &(ud, res) in results {
            // Match against in-flight entries in order.
            let pos = self.sq_inflight.iter().position(|s| s.user_data == ud);
            let Some(pos) = pos else {
                return Err(RingError::CompletionMismatch(ud));
            };
            self.sq_inflight.remove(pos);
            if self.cq_ready.len() >= self.cq_entries {
                return Err(RingError::CqFull(self.cq_entries));
            }
            self.cq_ready.push_back(Cqe {
                user_data: ud,
                res,
                flags: 0,
            });
            self.cq_tail = (self.cq_tail + 1) % self.cq_entries.max(1);
            produced += 1;
        }
        Ok(produced)
    }

    /// Convenience: complete the N oldest in-flight SQEs with a
    /// result function.
    pub fn complete_oldest<F>(&mut self, n: usize, f: F) -> RingResult<usize>
    where
        F: Fn(&Sqe) -> i32,
    {
        let mut produced = 0;
        for _ in 0..n {
            let Some(sqe) = self.sq_inflight.pop_front() else {
                break;
            };
            if self.cq_ready.len() >= self.cq_entries {
                return Err(RingError::CqFull(self.cq_entries));
            }
            let res = f(&sqe);
            self.cq_ready.push_back(Cqe {
                user_data: sqe.user_data,
                res,
                flags: 0,
            });
            self.cq_tail = (self.cq_tail + 1) % self.cq_entries.max(1);
            produced += 1;
        }
        Ok(produced)
    }

    /// Userspace consumes the oldest ready CQE.
    pub fn pop_cqe(&mut self) -> Option<Cqe> {
        let c = self.cq_ready.pop_front()?;
        self.cq_head = (self.cq_head + 1) % self.cq_entries.max(1);
        Some(c)
    }

    /// Drain all ready CQEs.
    pub fn drain_cqes(&mut self) -> Vec<Cqe> {
        let mut out = Vec::with_capacity(self.cq_ready.len());
        while let Some(c) = self.pop_cqe() {
            out.push(c);
        }
        out
    }

    /// Ring occupancy summary for reporting.
    pub fn stats(&self) -> RingStats {
        RingStats {
            sq_entries: self.sq_entries,
            cq_entries: self.cq_entries,
            pending: self.sq_pending.len(),
            inflight: self.sq_inflight.len(),
            ready: self.cq_ready.len(),
            sq_head: self.sq_head,
            sq_tail: self.sq_tail,
            cq_head: self.cq_head,
            cq_tail: self.cq_tail,
        }
    }
}

/// Snapshot of ring counters.
#[derive(Debug, Clone, Serialize)]
pub struct RingStats {
    /// SQ capacity.
    pub sq_entries: usize,
    /// CQ capacity.
    pub cq_entries: usize,
    /// Pending SQEs.
    pub pending: usize,
    /// In-flight SQEs.
    pub inflight: usize,
    /// Ready CQEs.
    pub ready: usize,
    /// Kernel SQ head.
    pub sq_head: usize,
    /// SQ tail.
    pub sq_tail: usize,
    /// Userspace CQ head.
    pub cq_head: usize,
    /// CQ tail.
    pub cq_tail: usize,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ring(sq: usize, cq: usize) -> IoUring {
        IoUring::new(&RingParams {
            sq_entries: sq,
            cq_entries: cq,
        })
        .unwrap()
    }

    #[test]
    fn new_validates_sizes() {
        assert!(IoUring::new(&RingParams {
            sq_entries: 0,
            cq_entries: 8
        })
        .is_err());
        assert!(IoUring::new(&RingParams {
            sq_entries: 7,
            cq_entries: 8
        })
        .is_err());
        assert!(IoUring::new(&RingParams {
            sq_entries: 8192,
            cq_entries: 8
        })
        .is_err());
        assert!(IoUring::new(&RingParams {
            sq_entries: 8,
            cq_entries: 16
        })
        .is_ok());
    }

    #[test]
    fn push_consume_complete_pop() {
        let mut r = ring(4, 8);
        r.submit_op(OpCode::Read, 100, 3, 512).unwrap();
        r.submit_op(OpCode::Write, 200, 4, 128).unwrap();
        assert_eq!(r.pending(), 2);
        assert_eq!(r.kernel_consume(), 2);
        assert_eq!(r.inflight(), 2);
        assert_eq!(r.pending(), 0);
        let n = r.complete(&[(100, 512), (200, 128)]).unwrap();
        assert_eq!(n, 2);
        assert_eq!(r.ready(), 2);
        let c0 = r.pop_cqe().unwrap();
        assert_eq!(c0.user_data, 100);
        assert_eq!(c0.res, 512);
        let c1 = r.pop_cqe().unwrap();
        assert_eq!(c1.user_data, 200);
        assert!(r.pop_cqe().is_none());
    }

    #[test]
    fn sq_full_rejected() {
        let mut r = ring(2, 8);
        r.submit_op(OpCode::Read, 1, 0, 0).unwrap();
        r.submit_op(OpCode::Read, 2, 0, 0).unwrap();
        assert!(matches!(
            r.submit_op(OpCode::Read, 3, 0, 0),
            Err(RingError::SqFull(2))
        ));
        r.kernel_consume();
        // in-flight still counts against capacity
        assert!(matches!(
            r.submit_op(OpCode::Read, 3, 0, 0),
            Err(RingError::SqFull(2))
        ));
    }

    #[test]
    fn cq_full_rejected() {
        let mut r = ring(8, 2);
        for i in 0..2u64 {
            r.submit_op(OpCode::Read, i, 0, 0).unwrap();
        }
        r.kernel_consume();
        r.complete_oldest(2, |_| 1).unwrap();
        r.submit_op(OpCode::Read, 9, 0, 0).unwrap();
        r.submit_op(OpCode::Read, 10, 0, 0).unwrap();
        r.kernel_consume();
        assert!(matches!(
            r.complete_oldest(1, |_| 1),
            Err(RingError::CqFull(2))
        ));
    }

    #[test]
    fn completion_mismatch_rejected() {
        let mut r = ring(4, 8);
        r.submit_op(OpCode::Read, 42, 0, 0).unwrap();
        r.kernel_consume();
        assert!(matches!(
            r.complete(&[(99, 0)]),
            Err(RingError::CompletionMismatch(99))
        ));
    }

    #[test]
    fn out_of_order_completion() {
        let mut r = ring(4, 8);
        r.submit_op(OpCode::Read, 1, 0, 0).unwrap();
        r.submit_op(OpCode::Write, 2, 0, 0).unwrap();
        r.kernel_consume();
        // complete second before first — allowed (real io_uring can
        // complete out of order)
        r.complete(&[(2, 5)]).unwrap();
        r.complete(&[(1, 3)]).unwrap();
        let cqes = r.drain_cqes();
        assert_eq!(cqes.len(), 2);
    }

    #[test]
    fn complete_oldest_fn() {
        let mut r = ring(4, 8);
        r.submit_op(OpCode::Read, 7, 0, 100).unwrap();
        r.kernel_consume();
        r.complete_oldest(1, |s| s.len_flags as i32).unwrap();
        let c = r.pop_cqe().unwrap();
        assert_eq!(c.res, 100);
    }

    #[test]
    fn wraparound_counters() {
        let mut r = ring(4, 4);
        for i in 0..4u64 {
            r.submit_op(OpCode::Read, i, 0, 0).unwrap();
        }
        r.kernel_consume();
        r.complete_oldest(4, |_| 1).unwrap();
        assert_eq!(r.stats().cq_tail, 0); // wrapped
        for c in r.drain_cqes() {
            assert_eq!(c.res, 1);
        }
        assert_eq!(r.stats().cq_head, 0);
    }
}

//! SigmaOS-io-uring — thin CLI entry point.
//!
//! The library lives in `src/lib.rs`; this binary only wires argv/stdout.

use sigmaos_io_uring_lib::{Component, ComponentLifecycle};

fn main() {
    let mut component = Component::new();
    if let Err(e) = component.init().and_then(|_| component.run()) {
        eprintln!("SigmaOS-io-uring: {e}");
        std::process::exit(1);
    }
    println!("SigmaOS-io-uring: ok");
}

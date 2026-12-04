extern crate alloc;
extern crate std;

use alloc::string::String;
use std::boxed::Box;

mod api_tests;
mod model_tests;
mod portability_tests;
mod small_range_tests;

#[cfg(feature = "serde")]
mod serde_tests;

#[cfg(feature = "new_range")]
mod new_range_tests;

/// A field capacity as the API reports it: clamped to `usize::MAX`, which
/// only bites for `u64` storage on targets narrower than 64 bits.
fn clamp(raw: u64) -> usize {
    raw.min(usize::MAX as u64) as usize
}

/// Runs `f`, which must panic, and returns its panic message.
#[track_caller]
fn panic_message<T>(f: impl FnOnce() -> T + std::panic::UnwindSafe) -> String {
    let payload: Box<dyn core::any::Any + Send> = match std::panic::catch_unwind(f) {
        Ok(_) => panic!("expected a panic"),
        Err(payload) => payload,
    };
    if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else if let Some(s) = payload.downcast_ref::<&str>() {
        String::from(*s)
    } else {
        panic!("panic payload is not a string")
    }
}

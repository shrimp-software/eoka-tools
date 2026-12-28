#![expect(
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_used,
    reason = "tests and examples fail loudly"
)]

mod api;
mod blocked;
mod catalog;
mod clearance;
mod downloads;
mod framing;
mod lifecycle;
mod overlap;
mod pages;
mod pointer;
mod script;
mod support;
mod tabs;
#[cfg(target_os = "linux")]
mod warm;

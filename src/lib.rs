pub mod app;
pub mod backup;
pub mod config;
pub mod db;
pub mod i18n;
pub mod scheduler;
pub mod web;

/// Version of the running binary, from Cargo.toml at compile time.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Short commit SHA the binary was built from (baked in by `build.rs`),
/// "unknown" when the build had neither git nor `KEHRKRAFT_GIT_SHA`.
pub const GIT_SHA: &str = env!("KEHRKRAFT_GIT_SHA");

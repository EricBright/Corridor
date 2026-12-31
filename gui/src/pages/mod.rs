//! One file per page. The shell in `main.rs` routes to these; each page
//! describes content only — chrome comes from `crate::widgets`, colour and
//! type from `crate::theme`. A layout tweak should touch one of these files,
//! never the 989-line monolith this replaced.

pub mod baselines;
pub mod corridors;
pub mod settings;
pub mod status;
pub mod watch;

//! The crate's integration tests, built as one test binary.

#[path = "../../../ops/tests/all/common/mod.rs"]
mod common;
#[path = "../../../pdf/tests/all/common/check.rs"]
mod pdf_check;

mod cli;
mod diagrams;
mod mcp;
mod torture;

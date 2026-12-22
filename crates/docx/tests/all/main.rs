//! The crate's integration tests, built as one test binary.

mod common;

mod check;
mod controls;
mod default_profile;
mod docx_round_trip;
mod field_read_back;
mod fixtures;
mod hostile_docx;
mod linear;
#[path = "../../src/linear_time.rs"]
mod linear_time;
mod marks;
mod marks_libreoffice;
mod mermaid;
mod nesting;
mod package;
mod sizes;
mod texts;
mod title_and_history;
mod translated;
mod typography;

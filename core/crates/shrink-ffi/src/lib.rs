//! UniFFI-биндинги Rust-ядра Shrink (шаг 25 плана).
//!
//! Наружу отдаётся версия ядра, версия схемы FFI и JSON-документы контракта
//! (`docs/ffi-contract.md`); ошибки типизированы через [`api::FfiError`], паника
//! не пересекает границу FFI. Функции принимают `String` по значению, потому что
//! этого требует сигнатура UniFFI-экспорта.
#![allow(clippy::needless_pass_by_value)]

uniffi::setup_scaffolding!();

pub mod api;
pub mod control;
pub mod convert;
pub mod events;
pub mod features;
pub mod flow;
pub mod layout;
pub mod metrics;
pub mod scanner;
pub mod soc;

pub use api::{core_version, ffi_schema_version};

#[cfg(test)]
mod tests;

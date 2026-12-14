//! The crate's one test harness (bmo-chat's docs/conventions.md, 「Rust builds」): each file of tests a
//! module of it, sharing the process.

mod support;

mod admission;
mod dependencies;
mod deploy;
mod hangul;
mod layout;
mod openapi;
mod routes;
mod service;
mod space;
mod store;

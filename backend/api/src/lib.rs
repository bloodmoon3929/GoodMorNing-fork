//! GoodMorning API (Rust). Layers: controller (View) → service (ViewModel)
//! → repository → PostgreSQL, with model and constant shared by all.
//! See docs/backend-rust-design.md for the rules this crate follows.

// Team naming rule: functions are verbNoun, variables nounNoun (camelCase).
#![allow(non_snake_case)]

pub mod config;
pub mod constant;
pub mod controller;
pub mod database;
pub mod error;
pub mod model;
pub mod repository;
pub mod service;
pub mod state;

pub use controller::buildRouter;

//! The program `ornis-practical-test` of version 0.2.0 (PRT): it gets a candidate of the bundled
//! provider, creates the local authority and the leaves, publishes the names, runs the candidate
//! as an unprivileged service, and serves a test client and the root pages, so that IDP-5 and
//! NET-2 are tried on real devices and in CI.
//!
//! The time comes only from [`ornis_clock::Clock`] and random bytes only from
//! [`randomness::Randomness`]; no key, token, secret or one-time link is ever written to a log or
//! a file outside the declared places (PRT-2.5).
#![forbid(unsafe_code)]

pub mod administration;
pub mod administrator;
pub mod arguments;
pub mod authority_files;
pub mod candidate;
pub mod candidate_file;
pub mod catalog;
pub mod connection;
pub mod dispatch;
pub mod dns_message;
pub mod download;
pub mod environment;
pub mod firewall;
pub mod http;
pub mod language;
pub mod layout;
pub mod name_question;
pub mod names;
pub mod network;
pub mod oidc;
pub mod output;
pub mod permissions;
pub mod pins;
pub mod placeholders;
pub mod ports;
pub mod program;
pub mod provider;
pub mod randomness;
pub mod result_page;
pub mod root_pages;
pub mod running;
pub mod secrets;
pub mod server;
pub mod service;
pub mod start;
mod start_service;
pub mod steps;
pub mod system_programs;
pub mod test_client;

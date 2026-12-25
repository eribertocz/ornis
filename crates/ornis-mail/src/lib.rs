//! The door of the mail (NTC-1.2, ACS-3.7, ACS-6.2): it sends one letter through the mail server of the customer.
//!
//! It opens no connection: the program gives it one, through the one door of the outbound connections
//! (ENG-1.14), and secures it. Nothing is said to a server before the connection is inside TLS, but the few words
//! with which SMTP asks for it; a server that does not offer TLS receives nothing (CFG-2).
#![forbid(unsafe_code)]

mod greeting;
mod message;
mod smtp;
mod starting;

pub use greeting::Connection;
pub use smtp::{Addresses, Opening, Password, Security, Server, SmtpMail, Way};

//! The lines the program prints: each text of PRT-6 in the language of PRT-2.9, with a line end,
//! on standard output.

use crate::catalog::{Catalog, Message};
use std::io::Write;

/// Where the texts of the program go.
pub trait Output {
    /// Print the text of `message` and a line end.
    fn line(&mut self, message: &Message);

    /// The text of `message`, every placeholder filled, without printing it.
    fn render(&self, message: &Message) -> String;
}

/// The texts of a catalog, written to a stream.
pub struct Printer<W: Write> {
    catalog: Catalog,
    stream: W,
}

impl<W: Write> Printer<W> {
    /// A printer of the texts of `catalog` to `stream`.
    pub const fn new(catalog: Catalog, stream: W) -> Self {
        Self { catalog, stream }
    }

    /// The stream, once every text is printed.
    pub fn into_stream(self) -> W {
        self.stream
    }
}

impl<W: Write> Output for Printer<W> {
    fn line(&mut self, message: &Message) {
        let text = self.catalog.render(message);
        // A text that cannot be written cannot be told either: the exit code still says it.
        let _written = writeln!(self.stream, "{text}").and_then(|()| self.stream.flush());
    }

    fn render(&self, message: &Message) -> String {
        self.catalog.render(message)
    }
}

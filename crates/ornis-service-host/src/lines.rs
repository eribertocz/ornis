//! The output of a module, line by line (PRC-8.6).

use std::io::{ErrorKind, Read};

/// The most bytes of a line, its end not counted: 64 KiB.
pub const LINE_LIMIT: usize = 64 * 1024;

/// How much is read at once.
const PIECE: usize = 64 * 1024;

/// Cuts what it is given into lines.
#[derive(Debug, Default)]
struct Cutter {
    line: Vec<u8>,
}

impl Cutter {
    /// Take the next bytes, and give each line that ends in them, with its line end.
    fn take(&mut self, mut bytes: &[u8], each: &mut dyn FnMut(Vec<u8>)) {
        while let Some(end) = bytes.iter().position(|byte| *byte == b'\n') {
            self.add(&bytes[..end]);
            bytes = &bytes[end + 1..];
            self.end(each);
        }
        self.add(bytes);
    }

    /// Add to the line what still fits in it: the rest is cut.
    fn add(&mut self, bytes: &[u8]) {
        let room = LINE_LIMIT - self.line.len();
        self.line.extend_from_slice(&bytes[..bytes.len().min(room)]);
    }

    fn end(&mut self, each: &mut dyn FnMut(Vec<u8>)) {
        self.line.push(b'\n');
        each(std::mem::take(&mut self.line));
    }
}

/// Read `output` to its end and give each line, with its line end. A last line without one gets it.
/// The memory used does not grow with a line that never ends.
pub fn each_line(output: &mut dyn Read, each: &mut dyn FnMut(Vec<u8>)) {
    let mut cutter = Cutter::default();
    let mut piece = vec![0; PIECE];
    loop {
        match output.read(&mut piece) {
            Ok(0) => break,
            Ok(read) => cutter.take(&piece[..read], each),
            Err(error) if error.kind() == ErrorKind::Interrupted => {}
            Err(_) => break,
        }
    }
    if !cutter.line.is_empty() {
        cutter.end(each);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(output: &[u8]) -> Vec<Vec<u8>> {
        let mut found = Vec::new();
        each_line(&mut &*output, &mut |line| found.push(line));
        found
    }

    #[test]
    fn prc_8_6_case_19b_a_line_of_1_mib_is_cut_at_64_kib() {
        let long = [vec![b'x'; 1 << 20], b"\nnext\n\nlast".to_vec()].concat();
        let found = lines(&long);
        assert_eq!(found.len(), 4);
        assert_eq!(found[0].len(), LINE_LIMIT + 1);
        assert!(found[0].ends_with(b"x\n"));
        assert_eq!(found[1..], [b"next\n".to_vec(), b"\n".to_vec(), b"last\n".to_vec()]);
        assert!(lines(b"").is_empty());
        // At the limit, a line is whole.
        let whole = [vec![b'y'; LINE_LIMIT], b"\n".to_vec()].concat();
        assert_eq!(lines(&whole), std::slice::from_ref(&whole));
    }
}

//! STARTTLS (RFC 3207): the few words before TLS, and none of what a server said before it is believed after it.

use crate::greeting::Connection;
use std::io::{Error, ErrorKind};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

/// The most bytes of one answer before TLS.
const LONGEST_ANSWER: usize = 8 * 1024;

/// The lines of one answer, whose code must be `code`. What comes with it and is not of it is refused: a
/// person in the middle would put there words that seem said inside TLS.
async fn answer(connection: &mut dyn Connection, code: &str) -> std::io::Result<Vec<String>> {
    let wrong = || Error::from(ErrorKind::InvalidData);
    let mut heard = Vec::new();
    let mut part = [0; 1024];
    loop {
        let read = connection.read(&mut part).await?;
        if read == 0 {
            return Err(ErrorKind::UnexpectedEof.into());
        }
        heard.extend_from_slice(&part[..read]);
        if heard.len() > LONGEST_ANSWER {
            return Err(ErrorKind::FileTooLarge.into());
        }
        // A letter may come in two parts, so only whole lines are read as text.
        let Some(whole) = heard.strip_suffix(b"\r\n") else {
            continue;
        };
        let whole = std::str::from_utf8(whole).map_err(|_| wrong())?;
        let lines: Vec<String> = whole.split("\r\n").map(str::to_owned).collect();
        let is_last = |line: &String| line.as_bytes().get(3) != Some(&b'-');
        match lines.iter().position(is_last) {
            None => {}
            Some(last) if last + 1 == lines.len() && lines.iter().all(|line| line.starts_with(code)) => {
                return Ok(lines);
            }
            Some(_) => return Err(wrong()),
        }
    }
}

/// Ask the server of `connection` for TLS. When it returns, the next bytes both ways are those of TLS.
pub(crate) async fn ask_for_tls(connection: &mut dyn Connection, hello: &str) -> std::io::Result<()> {
    answer(connection, "220").await?;
    connection.write_all(format!("EHLO {hello}\r\n").as_bytes()).await?;
    connection.flush().await?;
    let offered = answer(connection, "250").await?;
    let offers = |line: &String| {
        line.get(4..)
            .is_some_and(|word| word.trim().eq_ignore_ascii_case("STARTTLS"))
    };
    if !offered.iter().any(offers) {
        // It receives nothing else (CFG-2).
        return Err(ErrorKind::Unsupported.into());
    }
    connection.write_all(b"STARTTLS\r\n").await?;
    connection.flush().await?;
    answer(connection, "220").await.map(drop)
}

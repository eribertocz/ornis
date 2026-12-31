//! What nobody can guess: 256 random bits, for a cookie, for the token of a session and for a sign-in in progress.

use aws_lc_rs::constant_time::verify_slices_are_equal;
use aws_lc_rs::digest::{SHA256, digest};
use ornis_random::{Randomness, RandomnessError};
use std::fmt;

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
/// The letters of 256 bits in base64url.
const LENGTH: usize = 43;

/// A secret of 43 letters. It is never shown (PRI-6).
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Ticket(String);

impl fmt::Debug for Ticket {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Ticket")
    }
}

/// What is kept of a ticket to find it again: whoever reads the memory of the lists learns no cookie, and a search takes the
/// same time whatever is asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct Key([u8; 32]);

impl Key {
    /// That of `text`, whatever it is.
    pub fn of(text: &str) -> Self {
        Self::of_bytes(text.as_bytes())
    }

    /// That of `bytes`.
    pub fn of_bytes(bytes: &[u8]) -> Self {
        let mut key = [0; 32];
        key.copy_from_slice(digest(&SHA256, bytes).as_ref());
        Self(key)
    }
}

impl Ticket {
    /// A new one.
    pub fn draw(randomness: &dyn Randomness) -> Result<Self, RandomnessError> {
        let mut bytes = [0; 32];
        randomness.fill(&mut bytes)?;
        let mut text = String::with_capacity(LENGTH);
        for piece in bytes.chunks(3) {
            let number = piece
                .iter()
                .fold(0_usize, |number, byte| number << 8 | usize::from(*byte));
            let number = number << (8 * (3 - piece.len()));
            for place in 0..=piece.len() {
                text.push(char::from(ALPHABET[number >> (18 - 6 * place) & 63]));
            }
        }
        Ok(Self(text))
    }

    /// Its text, for the one browser that it is for.
    pub fn expose(&self) -> &str {
        &self.0
    }

    /// What is kept of it.
    pub fn key(&self) -> Key {
        Key::of(&self.0)
    }

    /// Whether `text` is it, in the same time whatever it says.
    pub fn is(&self, text: &str) -> bool {
        verify_slices_are_equal(self.0.as_bytes(), text.as_bytes()).is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::{LENGTH, Ticket};
    use ornis_random::{CountingRandomness, FailingRandomness};

    #[test]
    fn adm_1_4_a_ticket_has_43_letters_of_a_cookie_and_is_never_shown() {
        let ticket = Ticket::draw(&CountingRandomness::starting_at(0)).map(|ticket| (format!("{ticket:?}"), ticket));
        let Ok((shown, ticket)) = ticket else {
            return assert!(ticket.is_ok());
        };
        assert_eq!(ticket.expose(), "AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8");
        assert_eq!((ticket.expose().len(), shown.as_str()), (LENGTH, "Ticket"));
        assert!(ticket.is(ticket.expose()) && !ticket.is("") && !ticket.is(&ticket.expose()[1..]));
        assert!(Ticket::draw(&FailingRandomness).is_err());
    }
}

//! The code that lets a phone in.

use std::fmt::{self, Display, Formatter};

/// Without the ones that look like others: i, l, o and 1. There are 32, so that each one is as likely.
const LETTERS: &[u8; 32] = b"abcdefghjkmnpqrstuvwxyz023456789";

/// With this many, guessing takes years even at thousands of tries a second.
const LENGTH: usize = 8;

#[derive(Clone, Copy)]
pub(crate) struct Code([u8; LENGTH]);

impl Code {
    pub fn new() -> Result<Self, getrandom::Error> {
        let mut bytes = [0; LENGTH];
        getrandom::fill(&mut bytes)?;
        Ok(Self(bytes.map(|byte| LETTERS[usize::from(byte % 32)])))
    }

    /// Takes the same time wherever the first wrong letter is, so that nobody can guess them one by one.
    pub fn is(&self, text: &str) -> bool {
        let pairs = self.0.iter().zip(text.as_bytes());
        let difference = pairs.fold(0, |difference, (a, b)| difference | (a ^ b));
        text.len() == LENGTH && difference == 0
    }
}

impl Display for Code {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        self.0
            .iter()
            .try_for_each(|letter| write!(f, "{}", char::from(*letter)))
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn each_code_is_another_one() {
        let codes: HashSet<_> = (0..100).map(|_| Code::new().unwrap().to_string()).collect();
        assert_eq!(codes.len(), 100);
        let letters: HashSet<_> = codes.iter().flat_map(|code| code.bytes()).collect();
        // Missing one of them in 800 letters is a chance of one in billions.
        assert_eq!(letters, LETTERS.iter().copied().collect());
        assert!(codes.iter().all(|code| code.len() == LENGTH));
    }

    #[test]
    fn only_the_whole_code_is_right() {
        let code = Code(*b"abcdefgh");
        assert!(code.is("abcdefgh"));
        // The last two differ from it by the same bits, which must not cancel each other out.
        for wrong in [
            "",
            "abcdefg",
            "abcdefghj",
            "ABCDEFGH",
            "abcdefgj",
            "bbcdefgh",
            "badcefgh",
        ] {
            assert!(!code.is(wrong), "{wrong}");
        }
    }
}

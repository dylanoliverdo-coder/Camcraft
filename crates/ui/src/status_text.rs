//! #5955: the shell's status message with a write serial. Every write -
//! an assignment through `*status = ...`, `+=`, `push_str`, `clear`, or a
//! `&mut String` handed on - goes through `DerefMut`, which bumps the
//! serial, so the status toast sees the same words written again as a new
//! message. Reads go through `Deref` to the `String`.
//! Provenance: our own code over the standard library's `Deref`.

use std::fmt;
use std::ops::{Deref, DerefMut};

/// The status message and the count of its writes.
#[derive(Default)]
pub struct StatusText {
    text: String,
    serial: u64,
}

impl StatusText {
    /// How many writes the status has had; a new write is a new message.
    #[must_use]
    pub fn serial(&self) -> u64 {
        self.serial
    }
}

impl From<String> for StatusText {
    fn from(text: String) -> Self {
        Self { text, serial: 0 }
    }
}

impl Deref for StatusText {
    type Target = String;
    fn deref(&self) -> &String {
        &self.text
    }
}

impl DerefMut for StatusText {
    fn deref_mut(&mut self) -> &mut String {
        self.serial = self.serial.wrapping_add(1);
        &mut self.text
    }
}

impl fmt::Display for StatusText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text)
    }
}

impl fmt::Debug for StatusText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.text, f)
    }
}

impl PartialEq<str> for StatusText {
    fn eq(&self, other: &str) -> bool {
        self.text == other
    }
}

impl PartialEq<&str> for StatusText {
    fn eq(&self, other: &&str) -> bool {
        self.text == *other
    }
}

impl PartialEq<String> for StatusText {
    fn eq(&self, other: &String) -> bool {
        &self.text == other
    }
}

impl PartialEq<StatusText> for str {
    fn eq(&self, other: &StatusText) -> bool {
        self == other.text
    }
}

impl PartialEq<StatusText> for &str {
    fn eq(&self, other: &StatusText) -> bool {
        *self == other.text
    }
}

impl PartialEq<StatusText> for String {
    fn eq(&self, other: &StatusText) -> bool {
        *self == other.text
    }
}

#[cfg(test)]
mod tests {
    use super::StatusText;

    #[test]
    fn every_write_bumps_the_serial_and_a_read_does_not() {
        let mut s = StatusText::from(String::from("ready"));
        let at = s.serial();
        assert_eq!(s.len(), 5, "a read");
        assert_eq!(s.serial(), at, "a read is no write");
        *s = String::from("saved");
        let one = s.serial();
        assert!(one > at, "an assignment is a write");
        *s = String::from("saved");
        assert!(s.serial() > one, "the same words written again are a new write");
        let two = s.serial();
        s.push_str(" twice");
        assert!(s.serial() > two, "an edit in place is a write");
        assert_eq!(s, "saved twice");
    }
}

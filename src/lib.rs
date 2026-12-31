//! Frame successive byte chunks into candidate NMEA 0183 sentences.
//!
//! This crate holds a buffer across calls. A complete stream line starts
//! with `$` and ends at `\n`. The yielded string strips a trailing `\r` and
//! does not include the terminator. The crate does not open a serial port,
//! check a checksum, parse fields, or emit facts. A framed sentence is not
//! a checksum proof.
//!
//! ```
//! use nmea_lines::NmeaLines;
//!
//! let mut lines = NmeaLines::new();
//! let framed = lines.push(b"$SDDPT,1.50,0.0*63\r\n");
//! assert!(framed.error.is_none());
//! assert_eq!(framed.lines, vec!["$SDDPT,1.50,0.0*63"]);
//! ```

#![forbid(unsafe_code)]

use std::fmt;

/// Incomplete buffer cap, in bytes, without counting the newline.
///
/// NMEA 0183 limits a sentence to 82 characters including `$` and the
/// `<CR><LF>` terminator. This crate refuses unbounded growth at 82 bytes
/// of payload still waiting for `\n`.
pub const MAX_INCOMPLETE_BYTES: usize = 82;

/// Why a chunk could not finish framing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FrameError {
    /// The incomplete buffer grew past [`MAX_INCOMPLETE_BYTES`] without `\n`.
    Overlong { len: usize },
    /// A `$` candidate contained a byte other than ASCII, `\r`, or `\n`.
    NonAscii { byte: u8 },
}

impl fmt::Display for FrameError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FrameError::Overlong { len } => write!(
                f,
                "buffer exceeded {MAX_INCOMPLETE_BYTES} bytes without a newline ({len} bytes)"
            ),
            FrameError::NonAscii { byte } => {
                write!(f, "non-ASCII payload byte 0x{byte:02X}")
            }
        }
    }
}

impl std::error::Error for FrameError {}

/// Result of feeding one chunk.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PushResult {
    /// Complete `$` candidate sentences from this chunk, in order.
    /// Each string starts with `$` and has the trailing `\r` and `\n` removed.
    pub lines: Vec<String>,
    /// Set when an incomplete line was refused. The buffer is empty after
    /// an error. `lines` never contains a partial sentence.
    pub error: Option<FrameError>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Idle,
    Dollar,
    Bang,
}

/// Holds leftover bytes between chunk calls.
#[derive(Clone, Debug)]
pub struct NmeaLines {
    buf: Vec<u8>,
    mode: Mode,
    discarded: u64,
    skipped_bang: u64,
}

impl Default for NmeaLines {
    fn default() -> Self {
        Self::new()
    }
}

impl NmeaLines {
    /// Start with an empty buffer.
    pub fn new() -> Self {
        Self {
            buf: Vec::new(),
            mode: Mode::Idle,
            discarded: 0,
            skipped_bang: 0,
        }
    }

    /// Bytes discarded because they sat before `$` or `!`.
    pub fn discarded_bytes(&self) -> u64 {
        self.discarded
    }

    /// Completed `!` lines that were skipped. AIS stays a different family.
    pub fn skipped_bang_lines(&self) -> u64 {
        self.skipped_bang
    }

    /// Bytes currently held for an incomplete line.
    pub fn pending_len(&self) -> usize {
        self.buf.len()
    }

    /// Feed the next chunk. A chunk may be empty, partial, or several
    /// sentences long.
    pub fn push(&mut self, chunk: &[u8]) -> PushResult {
        let mut lines = Vec::new();
        let mut error = None;

        for &byte in chunk {
            match self.mode {
                Mode::Idle => self.take_idle(byte),
                Mode::Dollar | Mode::Bang => {
                    if let Some(err) = self.take_framed(byte, &mut lines) {
                        if error.is_none() {
                            error = Some(err);
                        }
                    }
                }
            }
        }

        PushResult { lines, error }
    }

    fn take_idle(&mut self, byte: u8) {
        match byte {
            b'$' => {
                self.buf.clear();
                self.buf.push(byte);
                self.mode = Mode::Dollar;
            }
            b'!' => {
                self.buf.clear();
                self.buf.push(byte);
                self.mode = Mode::Bang;
            }
            _ => {
                self.discarded += 1;
            }
        }
    }

    fn take_framed(&mut self, byte: u8, lines: &mut Vec<String>) -> Option<FrameError> {
        if byte == b'\n' {
            self.finish_line(lines);
            return None;
        }

        if self.mode == Mode::Dollar && !byte.is_ascii() {
            self.reset_line();
            return Some(FrameError::NonAscii { byte });
        }

        self.buf.push(byte);
        if self.buf.len() > MAX_INCOMPLETE_BYTES {
            let len = self.buf.len();
            self.reset_line();
            return Some(FrameError::Overlong { len });
        }
        None
    }

    fn finish_line(&mut self, lines: &mut Vec<String>) {
        if self.buf.last() == Some(&b'\r') {
            self.buf.pop();
        }
        match self.mode {
            Mode::Dollar => {
                // `$` lines are ASCII because non-ASCII payload bytes are refused
                // as they arrive. The yielded string is a candidate, not a proof.
                let line = String::from_utf8(self.buf.clone())
                    .expect("dollar candidate is ASCII after framing");
                lines.push(line);
            }
            Mode::Bang => {
                self.skipped_bang += 1;
            }
            Mode::Idle => {}
        }
        self.reset_line();
    }

    fn reset_line(&mut self) {
        self.buf.clear();
        self.mode = Mode::Idle;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_chunk_yields_nothing() {
        let mut lines = NmeaLines::new();
        let framed = lines.push(b"");
        assert!(framed.lines.is_empty());
        assert!(framed.error.is_none());
        assert_eq!(lines.pending_len(), 0);
    }

    #[test]
    fn bad_checksum_still_yields_the_candidate() {
        let mut lines = NmeaLines::new();
        let framed = lines.push(b"$SDDPT,1.50,0.0*00\r\n");
        assert_eq!(framed.lines, vec!["$SDDPT,1.50,0.0*00"]);
        assert!(framed.error.is_none());
    }

    #[test]
    fn eighty_two_bytes_without_newline_stay_buffered() {
        let mut lines = NmeaLines::new();
        let mut payload = vec![b'$'];
        payload.extend(std::iter::repeat(b'A').take(MAX_INCOMPLETE_BYTES - 1));
        assert_eq!(payload.len(), MAX_INCOMPLETE_BYTES);
        let framed = lines.push(&payload);
        assert!(framed.lines.is_empty());
        assert!(framed.error.is_none());
        assert_eq!(lines.pending_len(), MAX_INCOMPLETE_BYTES);
    }
}

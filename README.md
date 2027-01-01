# nmea-lines

[Source](https://github.com/SuperInstance/nmea-lines) · [API docs](https://docs.rs/nmea-lines) · [crates.io](https://crates.io/crates/nmea-lines)

`nmea-lines` turns successive byte chunks into candidate NMEA 0183 sentences. The crate holds a buffer across calls. A chunk may be empty, a partial sentence, or several sentences. A yielded line starts with `$`. The stream line ends at `\n`. A trailing `\r` is stripped. The yielded string does not include the terminator.

This is a framer. It does not open a serial port, set a baud rate, or reconnect. It does not check a checksum, parse fields, assign a `nmeaN` id, or emit facts. A framed sentence is not a checksum proof.

`nmea-lift` stays sentence-in, facts-or-reject. Pass each yielded line to that crate when you want facts.

## Install

```sh
cargo add nmea-lines
```

Library name: `nmea_lines`.

## Level 1 — frame one sentence

```rust
use nmea_lines::NmeaLines;

let mut lines = NmeaLines::new();
let framed = lines.push(b"$SDDPT,1.50,0.0*63\r\n");
assert_eq!(framed.lines, vec!["$SDDPT,1.50,0.0*63"]);
```

The same sentence may arrive in three reads. The buffer keeps the unfinished prefix until `\n` arrives.

## Level 2 — junk, AIS, and the length cap

Bytes before `$` are discarded and counted. `discarded_bytes` is that count.

A completed line that starts with `!` is AIS, a different family. This crate skips those lines and counts them in `skipped_bang_lines`. It does not yield them as `$` sentences.

A line with no newline stays buffered and is not yielded. If the incomplete buffer exceeds 82 bytes without a newline, `push` reports `FrameError::Overlong`, clears the buffer, and yields no partial sentence.

`nmea-lift` takes `&str`. A `$` payload byte that is not ASCII, other than the `\r` and `\n` terminators, is `FrameError::NonAscii`. The incomplete line is cleared and is not yielded.

## Level 3 — hand a candidate to nmea-lift

```rust
use nmea_lift::{lift_sentence, Lifted};
use nmea_lines::NmeaLines;

let mut lines = NmeaLines::new();
let framed = lines.push(b"$SDDPT,1.50,0.0*63\r\n");
match lift_sentence("nmea1", &framed.lines[0]) {
    Lifted::Facts(facts) => println!("{} facts", facts.len()),
    Lifted::Rejected(reason) => println!("rejected: {reason:?}"),
}
```

A bad checksum still yields the candidate line. The lifter is the crate that refuses it. Framing and lifting stay separate so a split read cannot be mistaken for a checksum pass.

## Level 4 — what a framed sentence does not prove

A complete `$` line shows that the bytes started with `$` and ended at `\n`. It does not show that the checksum matches, that the talker is the device you meant, or that a later query interpreted the units correctly. `nmea-lift` checks the checksum. This crate only frames.

The battle tests split one DPT sentence across three chunks, take two sentences from one chunk, count leading junk, hold a line with no newline, refuse an overlong buffer, start a new line from a later chunk after `Overlong`, skip `!AIVDM`, and lift one yielded DPT line through `nmea-lift`.

## For agents

1. Call `NmeaLines::push` with each chunk. Do not treat a missing newline as a sentence.
2. Pass each yielded `$` line to `nmea-lift` if you need facts. Do not invent facts here.
3. On `FrameError`, record the error. The buffer is already clear. Do not yield the partial bytes.
4. Count `!` lines as skipped AIS. Do not feed them to `nmea-lift` as `$` sentences.
5. Read [docs/guide.md](docs/guide.md) for the framing rules and [docs/agents.md](docs/agents.md) for the call contract.

## Related crates

- [`byte-source`](https://crates.io/crates/byte-source): reads the chunks this crate frames
- [`nmea-lift`](https://crates.io/crates/nmea-lift): checks a framed sentence: GGA, DPT, DBT, RMC
- [`nmea-course`](https://crates.io/crates/nmea-course): the same for VTG, HDT, GLL
- [`nmea-mwv`](https://crates.io/crates/nmea-mwv): the same for MWV wind

## License

MIT OR Apache-2.0.

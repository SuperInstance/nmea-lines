# nmea-lines agent contract

## Call

- `NmeaLines::new()`
- `NmeaLines::push(chunk: &[u8]) -> PushResult`
- `NmeaLines::discarded_bytes() -> u64`
- `NmeaLines::skipped_bang_lines() -> u64`
- `NmeaLines::pending_len() -> usize`
- `MAX_INCOMPLETE_BYTES` is `82`

`PushResult` has `lines: Vec<String>` and `error: Option<FrameError>`.

## Success

Each string in `lines` starts with `$`. The stream line ended at `\n`. A trailing `\r` was stripped. The terminator is not part of the yielded string. A bad checksum still yields the candidate.

## Failure

`FrameError::Overlong { len }` means the incomplete buffer grew past 82 bytes without a newline. The display text is `buffer exceeded 82 bytes without a newline ({len} bytes)`. The buffer is cleared. No partial sentence is yielded.

`FrameError::NonAscii { byte }` means a `$` payload byte was not ASCII. `\r` and `\n` are allowed as terminators. The buffer is cleared. No partial sentence is yielded.

On either error, `lines` may still hold `$` sentences that completed earlier in the same chunk.

## Invariants

- The buffer survives across `push` calls.
- A line with no newline stays buffered and is not yielded.
- Bytes before `$` or `!` are discarded and counted.
- A completed `!` line is skipped and counted. It is not a `$` sentence.
- This crate does not check a checksum, parse fields, assign a `nmeaN` id, or emit facts.
- This crate does not open a serial port, set a baud rate, or reconnect.
- A framed sentence is not a checksum proof.

## Out of scope

Serial I/O, checksum verification, field parsing, AIS lifting, fact emission, and query answering. Those jobs belong to the caller or to `nmea-lift`.

## Does not prove

A framed sentence is not a checksum proof. A complete `$` line does not prove that the checksum matches, that the talker is the intended device, or that a later query used the units correctly.

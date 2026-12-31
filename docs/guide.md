# nmea-lines guide

## Why framing is a separate crate

A boat feed is a stream of bytes. One `read` is not one sentence. A sentence may split across reads, and one read may hold two sentences. `nmea-lift` takes one line or a text of lines. It does not assemble a sentence from partial reads, and it does not open a serial port.

`nmea-lines` is the buffer between those two facts. The caller still owns the device: open, baud, and reconnect stay outside this crate.

## What a yielded line is

The framer looks for `$`, then for `\n`. Bytes before `$` are discarded and counted. When `\n` arrives, a trailing `\r` is stripped. The yielded string starts with `$` and does not include `\r` or `\n`.

```text
chunk:  $SDDPT,1.50,0.0*63\r\n
yield:  $SDDPT,1.50,0.0*63
```

A line with no newline stays in the buffer. The next chunk continues that line.

Two sentences in one chunk yield two lines, in order.

## Checksum is not this crate's job

`$SDDPT,1.50,0.0*00` is a complete candidate. This crate yields it. `nmea-lift` then returns `BadChecksum` and emits no facts. A framed sentence is not a checksum proof.

The framer also does not parse fields, assign `nmea1`, or emit `depth_mm`.

## AIS uses `!`

NMEA 0183 sentences start with `$`. AIS sentences such as `!AIVDM` start with `!`. This crate treats `!` as a different family. A completed `!` line is skipped and counted in `skipped_bang_lines`. It is not yielded as a `$` sentence. `nmea-lift` would reject that line with `MissingDollar` if a caller passed it through.

Bytes before `!` are discarded and counted, the same way as bytes before `$`.

## The 82-byte cap

An incomplete buffer may hold at most 82 bytes. The 83rd byte without a newline is `FrameError::Overlong { len: 83 }`. The display text is:

```text
buffer exceeded 82 bytes without a newline (83 bytes)
```

The buffer is cleared. The partial sentence is not yielded. A later chunk can start a new line.

NMEA 0183 itself limits a sentence to 82 characters including `$` and `<CR><LF>`. The cap here is the growth refusal named in this crate's contract: 82 bytes waiting for a newline.

## Non-ASCII payload

`nmea-lift` takes `&str`. After `$`, a byte that is not ASCII is `FrameError::NonAscii`. `\r` and `\n` are ASCII terminators. The incomplete line is cleared and is not yielded. Non-ASCII bytes before `$` are discarded as junk and counted.

## Worked split

```text
push 1: $SDDPT,1
push 2: .50,0.0*
push 3: 63\r\n
```

The first two pushes yield nothing. The third yields `$SDDPT,1.50,0.0*63`.

## Composition with nmea-lift

1. Read bytes from the caller-owned device or file.
2. `push` each chunk into `NmeaLines`.
3. Pass each yielded line to `lift_sentence`.
4. Keep rejected lines out of the fact store.

The framer and the lifter stay separate so a split read cannot be mistaken for a checksum pass, and a checksum pass cannot be mistaken for a correct sensor.

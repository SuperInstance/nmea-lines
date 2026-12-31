use nmea_lift::{lift_sentence, Arg, Lifted};
use nmea_lines::{FrameError, NmeaLines, MAX_INCOMPLETE_BYTES};

const DPT: &[u8] = b"$SDDPT,1.50,0.0*63\r\n";
const DPT_LINE: &str = "$SDDPT,1.50,0.0*63";

#[test]
fn three_chunks_yield_one_dpt_line_without_cr() {
    let mut lines = NmeaLines::new();
    let first = lines.push(&DPT[..8]);
    assert!(first.lines.is_empty());
    assert!(first.error.is_none());
    let second = lines.push(&DPT[8..16]);
    assert!(second.lines.is_empty());
    assert!(second.error.is_none());
    let third = lines.push(&DPT[16..]);
    assert_eq!(third.lines, vec![DPT_LINE]);
    assert!(!third.lines[0].contains('\r'));
    assert!(third.error.is_none());
}

#[test]
fn two_sentences_in_one_chunk_yield_two_lines() {
    let mut lines = NmeaLines::new();
    let framed = lines.push(b"$SDDPT,1.50,0.0*63\r\n$SDDPT,8.00,0.0*6A\r\n");
    assert_eq!(
        framed.lines,
        vec!["$SDDPT,1.50,0.0*63", "$SDDPT,8.00,0.0*6A"]
    );
    assert!(framed.error.is_none());
}

#[test]
fn leading_junk_is_counted_and_the_sentence_is_yielded() {
    let mut lines = NmeaLines::new();
    let framed = lines.push(b"xx$SDDPT,1.50,0.0*63\r\n");
    assert_eq!(framed.lines, vec![DPT_LINE]);
    assert_eq!(lines.discarded_bytes(), 2);
    assert!(framed.error.is_none());
}

#[test]
fn a_line_with_no_newline_stays_buffered() {
    let mut lines = NmeaLines::new();
    let framed = lines.push(b"$SDDPT,1.50,0.0*63");
    assert!(framed.lines.is_empty());
    assert!(framed.error.is_none());
    assert_eq!(lines.pending_len(), b"$SDDPT,1.50,0.0*63".len());
}

#[test]
fn overlong_line_without_newline_errors_and_yields_nothing() {
    let mut lines = NmeaLines::new();
    let mut payload = vec![b'$'];
    payload.extend(std::iter::repeat(b'X').take(MAX_INCOMPLETE_BYTES));
    assert_eq!(payload.len(), MAX_INCOMPLETE_BYTES + 1);
    let framed = lines.push(&payload);
    assert!(framed.lines.is_empty());
    assert_eq!(
        framed.error,
        Some(FrameError::Overlong {
            len: MAX_INCOMPLETE_BYTES + 1
        })
    );
    assert_eq!(
        framed.error.as_ref().unwrap().to_string(),
        "buffer exceeded 82 bytes without a newline (83 bytes)"
    );
    assert_eq!(lines.pending_len(), 0);
}

#[test]
fn a_later_chunk_after_overlong_starts_a_new_line() {
    let mut lines = NmeaLines::new();
    let mut payload = vec![b'$'];
    payload.extend(std::iter::repeat(b'X').take(MAX_INCOMPLETE_BYTES));
    assert_eq!(payload.len(), MAX_INCOMPLETE_BYTES + 1);
    let overlong = lines.push(&payload);
    assert!(overlong.lines.is_empty());
    assert_eq!(
        overlong.error,
        Some(FrameError::Overlong {
            len: MAX_INCOMPLETE_BYTES + 1
        })
    );
    assert_eq!(lines.pending_len(), 0);

    let later = lines.push(DPT);
    assert_eq!(later.lines, vec![DPT_LINE]);
    assert!(later.error.is_none());
    assert_eq!(lines.pending_len(), 0);
}

#[test]
fn aivdm_line_is_not_yielded_as_a_dollar_sentence() {
    let mut lines = NmeaLines::new();
    let framed = lines.push(b"!AIVDM,1,1,,A,15M67FC000G?ufbE`FepT@3n@,0*5C\r\n");
    assert!(framed.lines.is_empty());
    assert!(framed.error.is_none());
    assert_eq!(lines.skipped_bang_lines(), 1);
}

#[test]
fn yielded_good_dpt_line_lifts() {
    let mut lines = NmeaLines::new();
    let framed = lines.push(DPT);
    assert_eq!(framed.lines, vec![DPT_LINE]);
    match lift_sentence("nmea1", &framed.lines[0]) {
        Lifted::Facts(facts) => {
            let depth = facts.iter().find(|fact| fact.pred == "depth_mm").unwrap();
            assert_eq!(depth.args[1], Arg::Int(1500));
        }
        other => panic!("expected facts, got {other:?}"),
    }
}

#[test]
fn non_ascii_payload_is_refused() {
    let mut lines = NmeaLines::new();
    let framed = lines.push(b"$SDDPT,1.50,\xff0.0*63\r\n");
    assert!(framed.lines.is_empty());
    assert_eq!(framed.error, Some(FrameError::NonAscii { byte: 0xff }));
    assert_eq!(lines.pending_len(), 0);
}

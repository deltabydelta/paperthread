//! Speech.
use crate::bench::*;
use serde_json::json;

/// A recording as the page makes it: one channel, 16000 samples a second.
fn recording(samples: impl Iterator<Item = i16>) -> Vec<u8> {
    let sound: Vec<u8> = samples.flat_map(i16::to_le_bytes).collect();
    let size = u32::try_from(sound.len()).unwrap();
    let mut file = b"RIFF".to_vec();
    file.extend((size + 36).to_le_bytes());
    file.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0\x80\x3e\0\0\0\x7d\0\0\x02\0\x10\0data");
    file.extend(size.to_le_bytes());
    file.extend(sound);
    file
}

#[test]
fn speech_is_written_down() {
    let bench = Bench::new();
    let pages = bench.pages();
    let speech = include_bytes!("../sound/jfk.wav"); // from a speech of 1961, free for everybody
    for language in ["en-US", "xx-YY"] {
        let (status, text) = pages.hear(speech, language);
        assert_eq!(status, 200, "{text}");
        let text = text.to_lowercase();
        assert!(text.contains("ask not what your country can do for you"), "{language}: {text}");
    }
    let left = std::fs::read_dir(bench.folder.path()).unwrap();
    assert!(!left.flatten().any(|f| f.path().extension().is_some_and(|e| e == "wav")), "the sound is not kept");
}

#[cfg(unix)]
#[test]
fn speech_is_written_down_when_the_command_is_a_link() {
    let folder = tempfile::tempdir().unwrap();
    let link = folder.path().join("paperthread");
    std::os::unix::fs::symlink(env!("CARGO_BIN_EXE_paperthread"), &link).unwrap();
    let sound = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/sound/jfk.wav");
    let done = std::process::Command::new(&link).args(["hear", sound]).output().unwrap();
    let text = String::from_utf8_lossy(&done.stdout).to_lowercase();
    assert!(text.contains("ask not what your country"), "{text} {}", String::from_utf8_lossy(&done.stderr));
}

#[test]
fn nothing_is_made_up_when_nobody_speaks() {
    let pages = Bench::new().pages();
    let mut state = 1u32;
    let fan = (0..16000 * 5).map(|_| {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        i16::try_from(state >> 23).unwrap() - 256
    });
    for sound in [recording(std::iter::repeat_n(0, 16000 * 5)), recording(fan), recording(std::iter::empty())] {
        assert_eq!(pages.hear(&sound, "en-US"), (200, r#"{"text":""}"#.into()));
    }
}

#[test]
fn a_broken_recording_is_refused_with_a_reason() {
    let pages = Bench::new().pages();
    let (status, text) = pages.hear(b"this is no sound", "en-US");
    assert!(status >= 400 && text.contains("could not be written down"), "{status} {text}");
}

#[cfg(unix)]
#[test]
fn another_program_can_write_down_speech() {
    let bench = Bench::new();
    std::fs::create_dir_all(&bench.library).unwrap();
    let settings = json!({"speech": ["sh", "-c", "echo $1; test -f $0 && echo there", "{file}", "{language}"]});
    std::fs::write(bench.library.join("settings.json"), settings.to_string()).unwrap();
    let (status, text) = bench.pages().hear(&recording([1, 2].into_iter()), "de-DE");
    assert_eq!((status, text.as_str()), (200, r#"{"text":"de-DE\nthere"}"#));
}

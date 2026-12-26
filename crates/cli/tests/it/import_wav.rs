//! `argos import` of a WAV sound file (T647): a column per channel with a sampling interval of 1/rate.

use std::path::PathBuf;
use std::process::Command;

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("argos-cli-wav-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn argos(args: &[&str]) -> (bool, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_argos")).args(args).output().expect("the program starts");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

#[test]
fn a_wav_file_imports_as_one_column_per_channel() {
    // 16-bit stereo at 8000 Hz, the file Origin 2016 was given.
    let samples: Vec<u8> = [0i16, -1, 1000, -1001, 32767, -32768].iter().flat_map(|v| v.to_le_bytes()).collect();
    let mut body = b"WAVEfmt \x10\x00\x00\x00\x01\x00\x02\x00".to_vec();
    body.extend_from_slice(&8000u32.to_le_bytes());
    body.extend_from_slice(&32000u32.to_le_bytes());
    body.extend_from_slice(&[4, 0, 16, 0]);
    body.extend_from_slice(b"data");
    body.extend_from_slice(&(samples.len() as u32).to_le_bytes());
    body.extend_from_slice(&samples);
    let mut bytes = b"RIFF".to_vec();
    bytes.extend_from_slice(&(body.len() as u32).to_le_bytes());
    bytes.extend_from_slice(&body);
    let dir = scratch("import");
    let path = dir.join("tone.wav");
    std::fs::write(&path, bytes).unwrap();
    let out_path = dir.join("tone.argos");
    let (ok, _, err) = argos(&["import", path.to_str().unwrap(), "-o", out_path.to_str().unwrap()]);
    assert!(ok, "{err}");
    let p = argos_io::project_file::load(&out_path).unwrap();
    let s = &p.workbooks().next().unwrap().sheets[0];
    assert_eq!(s.name, "tone");
    assert_eq!(s.columns[0].long_name, "tone-Left");
    assert_eq!(s.columns[1].numeric().unwrap(), [-1.0, -1001.0, -32768.0]);
    assert_eq!(s.columns[1].sampling.as_ref().unwrap().inc, 0.000125);
}

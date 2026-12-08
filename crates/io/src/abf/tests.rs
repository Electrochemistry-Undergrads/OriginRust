use super::*;

fn put<const N: usize>(b: &mut [u8], at: usize, v: [u8; N]) {
    b[at..at + N].copy_from_slice(&v);
}

/// One ABF 1 channel: name, units, instrument scale and offset.
struct Ch1(&'static str, &'static str, f32, f32);

/// An ABF 1.4 file: mode, sample interval (µs, all channels), samples per sweep, sweeps, channels, the synch array and
/// the interleaved int16 data.
fn abf1(
    mode: i16,
    interval: f32,
    per_sweep: i32,
    sweeps: i32,
    chans: &[Ch1],
    synch: &[(i32, i32)],
    data: &[i16],
) -> Vec<u8> {
    let mut b = vec![0u8; 2048];
    b[..4].copy_from_slice(b"ABF ");
    put(&mut b, 4, 1.4f32.to_le_bytes());
    put(&mut b, 8, mode.to_le_bytes());
    put(&mut b, 10, (data.len() as i32).to_le_bytes());
    put(&mut b, 16, sweeps.to_le_bytes());
    put(&mut b, 40, 4i32.to_le_bytes());
    put(&mut b, 120, (chans.len() as i16).to_le_bytes());
    put(&mut b, 122, interval.to_le_bytes());
    put(&mut b, 138, per_sweep.to_le_bytes());
    put(&mut b, 244, 10.0f32.to_le_bytes());
    put(&mut b, 252, 32768i32.to_le_bytes());
    for (i, c) in chans.iter().enumerate() {
        put(&mut b, 410 + 2 * i, (i as i16).to_le_bytes());
        let mut name = c.0.as_bytes().to_vec();
        name.resize(10, b' ');
        b[442 + 10 * i..452 + 10 * i].copy_from_slice(&name);
        let mut units = c.1.as_bytes().to_vec();
        units.resize(8, b' ');
        b[602 + 8 * i..610 + 8 * i].copy_from_slice(&units);
        put(&mut b, 730 + 4 * i, 1.0f32.to_le_bytes());
        put(&mut b, 922 + 4 * i, c.2.to_le_bytes());
        put(&mut b, 986 + 4 * i, c.3.to_le_bytes());
        put(&mut b, 1050 + 4 * i, 1.0f32.to_le_bytes());
    }
    let mut out = b;
    out.extend(data.iter().flat_map(|v| v.to_le_bytes()));
    if !synch.is_empty() {
        out.resize(out.len().div_ceil(512) * 512, 0);
        let block = (out.len() / 512) as i32;
        put(&mut out, 92, block.to_le_bytes());
        put(&mut out, 96, (synch.len() as i32).to_le_bytes());
        for (s, l) in synch {
            out.extend(s.to_le_bytes());
            out.extend(l.to_le_bytes());
        }
    }
    out
}

fn col(r: &AbfImport, c: usize) -> &Column {
    &r.workbook.sheets[0].columns[c]
}

fn close(a: &[f64], b: &[f64]) {
    assert_eq!(a.len(), b.len(), "{a:?} {b:?}");
    for (x, y) in a.iter().zip(b) {
        assert!((x - y).abs() < 1e-9, "{a:?} {b:?}");
    }
}

#[test]
fn a_gap_free_two_channel_file_as_origin_lays_out_2chtape() {
    // As Origin read its 2CHTAPE.DAT: Sheet1, Ch0 "Triangle" in mmHg (scale 0.2, offset 100) and Ch1 "Sine Wave" in V,
    // raw 9936 -> 115.1611328125 and -9472 -> -2.890625, sampled from 0 every 0.5 ms (250 µs × 2 channels).
    let f = abf1(
        3,
        250.0,
        0,
        0,
        &[Ch1("Triangle", "mmHg", 0.2, 100.0), Ch1("Sine Wave", "V", 1.0, 0.0)],
        &[],
        &[9936, -9472, 10352, -9728],
    );
    let r = read_abf(&f, "C:/data/2CHTAPE.DAT").unwrap();
    assert_eq!((r.version.as_str(), r.mode), ("1.4", "gap-free"));
    assert_eq!(r.workbook.long_name, "2CHTAPE.DAT");
    let s = &r.workbook.sheets[0];
    assert_eq!((s.name.as_str(), s.columns.len()), ("Sheet1", 2));
    let a = col(&r, 0);
    assert_eq!(
        (a.short_name.as_str(), a.long_name.as_str(), a.units.as_str(), a.comments.as_str()),
        ("Ch0", "Triangle", "mmHg", "Triangle")
    );
    close(a.numeric().unwrap(), &[115.1611328125, 115.7958984375]);
    let si = a.sampling.as_ref().unwrap();
    assert_eq!((si.x0, si.inc, si.units.as_str(), si.long_name.as_str()), (0.0, 0.5, "ms", "Time"));
    assert_eq!(col(&r, 1).short_name, "Ch1");
    close(col(&r, 1).numeric().unwrap(), &[-2.890625, -2.96875]);
}

#[test]
fn fixed_length_sweeps_start_at_the_synch_array_times() {
    // As FIXED.DAT: one channel, sweeps from the synch array (56 and 516 samples of 50 µs: 2.8 and 25.8 ms), named
    // Ep1, Ep2 with the long names "<name> #ep1".
    let f = abf1(2, 50.0, 2, 2, &[Ch1("IN 0", "pA", 0.1, 0.0)], &[(56, 2), (516, 2)], &[-704, -848, 100, 200]);
    let r = read_abf(&f, "FIXED.DAT").unwrap();
    assert_eq!(r.mode, "fixed-length events");
    let a = col(&r, 0);
    assert_eq!((a.short_name.as_str(), a.long_name.as_str(), a.comments.as_str()), ("Ep1", "IN 0 #ep1", "IN 0"));
    close(
        a.numeric().unwrap(),
        &[f64::from(-704.0f32 * (10.0f32 / 32768.0 / 0.1)), f64::from(-848.0f32 * (10.0f32 / 32768.0 / 0.1))],
    );
    assert!((a.sampling.as_ref().unwrap().x0 - 2.8).abs() < 1e-12);
    let b = col(&r, 1);
    assert_eq!(b.short_name, "Ep2");
    assert!((b.sampling.as_ref().unwrap().x0 - 25.8).abs() < 1e-12);
}

#[test]
fn episodic_sweeps_of_two_channels_follow_each_other() {
    // Episodic, two channels, two sweeps of 2 samples each per channel, no synch array: Ch0Ep1, Ch0Ep2, Ch1Ep1, Ch1Ep2;
    // sweep 2 starts after sweep 1 (4 samples × 50 µs = 0.2 ms); the per-channel interval is 0.1 ms.
    let f = abf1(5, 50.0, 4, 2, &[Ch1("A", "mV", 1.0, 0.0), Ch1("B", "pA", 1.0, 0.0)], &[], &[1, 2, 3, 4, 5, 6, 7, 8]);
    let r = read_abf(&f, "ep.abf").unwrap();
    let names: Vec<&str> = r.workbook.sheets[0].columns.iter().map(|c| c.short_name.as_str()).collect();
    assert_eq!(names, ["Ch0Ep1", "Ch0Ep2", "Ch1Ep1", "Ch1Ep2"]);
    // An unnamed channel gives "#ep1", as Origin's DACFILE.DAT.
    let f = abf1(5, 50.0, 2, 1, &[Ch1("", "pA", 1.0, 0.0)], &[], &[1, 2]);
    assert_eq!(col(&read_abf(&f, "dac.dat").unwrap(), 0).long_name, "#ep1");
    let unit = 10.0 / 32768.0;
    close(col(&r, 1).numeric().unwrap(), &[5.0 * unit, 7.0 * unit]);
    close(col(&r, 2).numeric().unwrap(), &[2.0 * unit, 4.0 * unit]);
    assert_eq!(col(&r, 3).long_name, "B #ep2");
    let si = col(&r, 1).sampling.as_ref().unwrap();
    assert!((si.x0 - 0.2).abs() < 1e-12 && (si.inc - 0.1).abs() < 1e-12);
}

/// An ABF 2.0 file with one or two channels of int16 data.
fn abf2(mode: i16, interval: f32, per_sweep: i32, sweeps: u32, chans: &[(&str, &str, f32)], data: &[i16]) -> Vec<u8> {
    let mut b = vec![0u8; 512 * 4];
    b[..4].copy_from_slice(b"ABF2");
    b[4..8].copy_from_slice(&[0, 0, 0, 2]);
    put(&mut b, 12, sweeps.to_le_bytes());
    let mut section = |k: usize, block: u32, size: u32, n: i64| {
        put(&mut b, 76 + 16 * k, block.to_le_bytes());
        put(&mut b, 80 + 16 * k, size.to_le_bytes());
        put(&mut b, 84 + 16 * k, n.to_le_bytes());
    };
    section(0, 1, 512, 1);
    section(1, 2, 128, chans.len() as i64);
    section(10, 3, 512, 1);
    section(11, 4, 2, data.len() as i64);
    // Protocol at block 1.
    let p = 512;
    put(&mut b, p, mode.to_le_bytes());
    put(&mut b, p + 2, interval.to_le_bytes());
    put(&mut b, p + 22, per_sweep.to_le_bytes());
    put(&mut b, p + 110, 10.0f32.to_le_bytes());
    put(&mut b, p + 118, 32768i32.to_le_bytes());
    // Strings at block 3: some bytes, then "Clampex", then the names and units.
    let mut strings = b"\x00\x00junk".to_vec();
    strings.extend(b"Clampex\0");
    for (name, units, _) in chans {
        strings.extend(name.as_bytes());
        strings.push(0);
        strings.extend(units.as_bytes());
        strings.push(0);
    }
    b[1536..1536 + strings.len()].copy_from_slice(&strings);
    for (i, (_, _, scale)) in chans.iter().enumerate() {
        let a = 1024 + 128 * i;
        put(&mut b, a + 28, 1.0f32.to_le_bytes());
        put(&mut b, a + 40, scale.to_le_bytes());
        put(&mut b, a + 48, 1.0f32.to_le_bytes());
        put(&mut b, a + 74, (1 + 2 * i as i32).to_le_bytes());
        put(&mut b, a + 78, (2 + 2 * i as i32).to_le_bytes());
    }
    b.extend(data.iter().flat_map(|v| v.to_le_bytes()));
    b
}

#[test]
fn abf2_gap_free_and_episodic() {
    // ABF 2 keeps the per-channel interval (100 µs -> 0.1 ms) and its names in the strings section.
    let f = abf2(3, 100.0, 0, 1, &[("IN 0", "pA", 0.5)], &[16384, -16384, 3276]);
    let r = read_abf(&f, "g.abf").unwrap();
    assert_eq!((r.version.as_str(), r.mode), ("2.0", "gap-free"));
    let a = col(&r, 0);
    assert_eq!((a.short_name.as_str(), a.long_name.as_str(), a.units.as_str()), ("Ch0", "IN 0", "pA"));
    close(a.numeric().unwrap(), &[10.0, -10.0, 3276.0 * 10.0 / 32768.0 / 0.5]);
    assert_eq!(a.sampling.as_ref().unwrap().inc, 0.1);
    let f = abf2(5, 20.0, 6, 2, &[("Vm", "mV", 1.0), ("Im", "pA", 1.0)], &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12]);
    let r = read_abf(&f, "e.abf").unwrap();
    let names: Vec<&str> = r.workbook.sheets[0].columns.iter().map(|c| c.long_name.as_str()).collect();
    assert_eq!(names, ["Vm #ep1", "Vm #ep2", "Im #ep1", "Im #ep2"]);
    let unit = 10.0 / 32768.0;
    close(col(&r, 3).numeric().unwrap(), &[8.0 * unit, 10.0 * unit, 12.0 * unit]);
    // Sweep 2 starts 6 samples of 10 µs (20 µs per channel / 2) after sweep 1.
    assert!((col(&r, 1).sampling.as_ref().unwrap().x0 - 0.06).abs() < 1e-12);
}

#[test]
fn refusals() {
    assert!(!looks_like_abf(b"\x00\x00\x80?old pclamp"));
    let e = read_abf(b"\x00\x00\x80?old pclamp header", "old.dat").unwrap_err().to_string();
    assert!(e.contains("older than ABF"), "{e}");
    assert!(read_abf(b"ABF \x00\x00", "short.abf").is_err());
}

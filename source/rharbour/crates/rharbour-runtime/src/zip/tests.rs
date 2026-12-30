use super::*;

fn pack(data: &[u8], level: i64, piece: usize) -> Vec<u8> {
    let mut out = Vec::new();
    let mut packer = Packer::new(level);
    for part in data.chunks(piece) {
        packer.write(part, &mut out);
    }
    packer.finish(&mut out);
    out
}

/// Different kinds of data, some longer than a few blocks.
fn samples() -> Vec<Vec<u8>> {
    let mut seed = 1u32;
    let mut random = move || {
        seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        (seed >> 16) as u8
    };
    let noise: Vec<u8> = (0..200_000).map(|_| random()).collect();
    let records: Vec<u8> = (0..6000).flat_map(|i| format!(" {i:>8}Name {:<30}{:>10}", i % 97, i * 7).into_bytes()).collect();
    let skewed: Vec<u8> = (0..150_000).map(|_| b'a' + (random().trailing_ones() as u8)).collect();
    vec![
        Vec::new(),
        b"a".to_vec(),
        b"abcabcabcabcabc".to_vec(),
        vec![0; 300_000],
        vec![7; BLOCK_SIZE],
        vec![7; BLOCK_SIZE + 1],
        [&noise[..70_000], &records, &noise[..70_000]].concat(),
        noise,
        records,
        skewed,
    ]
}

const BLOCK_SIZE: usize = 1 << 16;

#[test]
fn streams_of_all_levels() {
    for data in samples() {
        let mut before = usize::MAX;
        for level in [-1, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9] {
            let packed = pack(&data, level, 32_768);
            let (back, spare) = Inflater::new(&packed[..]).read_all().unwrap();
            assert!(back == data, "level {level}, {} bytes", data.len());
            assert_eq!(spare, 0);
            assert!(packed.len() <= data.len() + data.len() / 5000 + 16);
            if level == 0 || level == 1 || level == 6 {
                assert!(packed.len() <= before, "level {level}: {} > {before}", packed.len());
                before = packed.len();
            }
        }
        // The pieces do not matter.
        assert_eq!(pack(&data, 6, 32_768), pack(&data, 6, 999));
    }
}

#[test]
fn reading_in_pieces() {
    for data in samples() {
        let packed = pack(&data, 6, 1 << 20);
        let mut stream = Inflater::new(&packed[..]);
        let mut back = Vec::new();
        let mut buffer = [0; 1000];
        loop {
            let read = stream.read(&mut buffer).unwrap();
            back.extend_from_slice(&buffer[..read]);
            if read == 0 {
                break;
            }
        }
        assert!(back == data);
    }
}

#[test]
fn damaged_streams_end() {
    let data = samples().pop().unwrap();
    let packed = pack(&data[..20_000], 6, 1 << 20);
    assert!(matches!(Inflater::new(&packed[..packed.len() / 2]).read_all(), Err(Fault::Truncated)));
    // No change may panic or run for ever.
    for at in (0..packed.len()).step_by(7) {
        let mut bad = packed.clone();
        bad[at] ^= 0x55;
        let _ = Inflater::new(&bad[..]).read_all();
    }
}

struct Temp(std::path::PathBuf);

impl Temp {
    fn new(name: &str) -> Temp {
        Temp(std::env::temp_dir().join(format!("rharbour-zip-{}-{name}.zip", std::process::id())))
    }

    fn create(&self) -> File {
        File::options().read(true).write(true).create(true).truncate(true).open(&self.0).unwrap()
    }

    fn open(&self) -> File {
        File::options().read(true).write(true).open(&self.0).unwrap()
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn add(zip: &mut Writer, name: &str, data: &[u8], method: i64, password: Option<&[u8]>, large: bool) {
    let new = New {
        name: name.as_bytes(),
        stamp: Stamp::new((2026, 12, 30), 3661),
        method,
        level: -1,
        password,
        crc: crc32(0, data),
        large,
        ..New::default()
    };
    assert_eq!(zip.start(&new), code::OK);
    assert_eq!(zip.write(data), code::OK);
    assert_eq!(zip.end(), code::OK);
}

fn read(zip: &mut Reader, password: Option<&[u8]>) -> std::result::Result<Vec<u8>, i32> {
    zip.open_entry(password)?;
    let mut data = vec![0; zip.entry().unwrap().size as usize + 1];
    let read = zip.read(&mut data)?;
    data.truncate(read);
    match zip.close_entry() {
        code::OK => Ok(data),
        error => Err(error),
    }
}

#[test]
fn archive_round_trip() {
    let temp = Temp::new("round");
    let samples = samples();
    let mut zip = Writer::create(temp.create());
    for (i, data) in samples.iter().enumerate() {
        add(&mut zip, &format!("f{i}"), data, if i % 3 == 0 { 0 } else { 8 }, (i % 2 == 0).then_some(b"heslo"), i % 4 == 0);
    }
    assert_eq!(zip.close(Some(b"remark")), code::OK);

    let mut zip = Reader::open(temp.open()).unwrap();
    assert_eq!((zip.entries().len(), &zip.comment[..]), (samples.len(), &b"remark"[..]));
    for (i, data) in samples.iter().enumerate() {
        let entry = zip.entry().unwrap();
        assert_eq!((entry.stamp.date(), entry.stamp.time()), ((2026, 12, 30), (1, 1, 0)));
        assert_eq!(entry.encrypted(), i % 2 == 0);
        assert!(read(&mut zip, (i % 2 == 0).then_some(b"heslo")).unwrap() == *data);
        assert_eq!(zip.advance(), if i + 1 < samples.len() { code::OK } else { code::END_OF_LIST });
    }
    zip.first();
    zip.goto(zip.entries()[6].position);
    assert!(read(&mut zip, Some(b"jine")).is_err());
}

#[test]
fn append_and_delete() {
    let temp = Temp::new("append");
    std::fs::write(&temp.0, b"a program before the archive").unwrap();
    let mut zip = Writer::create_after(temp.open()).unwrap();
    add(&mut zip, "one", b"1111111111", 8, None, false);
    add(&mut zip, "two", b"2222222222", 8, None, true);
    drop(zip);
    let mut zip = Writer::append(temp.open()).unwrap();
    add(&mut zip, "three", b"3333333333", 0, Some(b"x"), false);
    assert_eq!(zip.close(Some(b"c")), code::OK);

    let small = Temp::new("deleted");
    let mut zip = Reader::open(temp.open()).unwrap();
    assert_eq!(zip.copy_without(small.create(), |e| e.name == b"one"), Ok((1, 2)));
    let mut zip = Reader::open(small.open()).unwrap();
    assert_eq!(zip.comment, b"c");
    assert_eq!(read(&mut zip, None).unwrap(), b"2222222222");
    assert_eq!(zip.advance(), code::OK);
    assert_eq!(read(&mut zip, Some(b"x")).unwrap(), b"3333333333");
}

#[test]
fn what_is_not_an_archive() {
    let temp = Temp::new("bad");
    let mut zip = Writer::create(temp.create());
    add(&mut zip, "one", b"1111111111", 8, None, false);
    drop(zip);
    let good = std::fs::read(&temp.0).unwrap();
    for at in 0..good.len() {
        std::fs::write(&temp.0, &good[..at]).unwrap();
        assert!(Reader::open(temp.open()).is_err());
        let mut bad = good.clone();
        bad[at] ^= 0xFF;
        std::fs::write(&temp.0, &bad).unwrap();
        if let Ok(mut zip) = Reader::open(temp.open()) {
            if zip.entry().is_some_and(|e| e.size < 1000) {
                let _ = read(&mut zip, None);
            }
        }
    }
}

//! Programs as one executable file.
//!
//! `rharbour build` writes a copy of its own executable (the runtime) with
//! the compiled program attached at the end:
//!
//! ```text
//! runtime image, zero bytes up to a multiple of 8
//! start function and terminal driver, each: u32 length, UTF-8 text
//! u32 count of the program's own modules (the rest is the PRG library)
//! u32 module count, then each: u32 length, `.rbc` data
//! zero bytes up to a multiple of 8
//! u64 length of the attached data (from the start function to here)
//! magic "RHBEXE", u16 version
//! ```
//!
//! At start the executable looks for the magic at its end. A signature of
//! Windows (Authenticode) is added behind the attached data, so the end is
//! then where the signature starts. All integers are little endian.
//!
//! A library (`.rbl`, a project with `-hblib`) is the magic "RHBLIB", u16
//! version, u32 module count and the modules in the same form.

use rharbour_bytecode::Module;
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

const MAGIC: &[u8; 6] = b"RHBEXE";
const VERSION: u16 = 2;
const FOOTER: u64 = 16;
const LIBRARY_MAGIC: &[u8; 6] = b"RHBLIB";
const LIBRARY_VERSION: u16 = 1;

/// A linked program.
#[derive(Clone, Debug, Default)]
pub struct Image {
    /// The main module, the other modules of the program, the PRG library.
    pub modules: Vec<Module>,
    /// How many of the modules are the program's own.
    pub own: usize,
    /// The function to start with instead of MAIN.
    pub entry: Option<String>,
    /// The terminal driver used without `//GT:`.
    pub gt: Option<String>,
}

fn damaged() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "the program attached to this executable is damaged",
    )
}

/// The signature of a Windows executable.
struct Signature {
    /// File offset of its entry in the data directory (offset and size).
    entry: u64,
    /// File offset of the signature itself.
    start: u64,
}

fn read_at<const N: usize>(file: &mut File, offset: u64) -> io::Result<[u8; N]> {
    let mut data = [0; N];
    file.seek(SeekFrom::Start(offset))?;
    file.read_exact(&mut data)?;
    Ok(data)
}

/// Finds the signature of a PE image; other files have none.
fn signature(file: &mut File) -> io::Result<Option<Signature>> {
    let length = file.seek(SeekFrom::End(0))?;
    if length < 0x40 || read_at::<2>(file, 0)? != *b"MZ" {
        return Ok(None);
    }
    let header = u64::from(u32::from_le_bytes(read_at(file, 0x3C)?));
    if header + 0xB0 > length || read_at::<4>(file, header)? != *b"PE\0\0" {
        return Ok(None);
    }
    // The optional header follows the 4 + 20 bytes of the file header;
    // its data directory starts at 96 (PE32) or 112 (PE32+).
    let optional = header + 24;
    let directory = match u16::from_le_bytes(read_at(file, optional)?) {
        0x10B => optional + 96,
        0x20B => optional + 112,
        _ => return Ok(None),
    };
    let entry = directory + 4 * 8;
    let start = u64::from(u32::from_le_bytes(read_at(file, entry)?));
    Ok((start != 0 && start <= length).then_some(Signature { entry, start }))
}

/// Zero bytes that bring `length` to a multiple of 8.
fn padding(length: usize) -> &'static [u8] {
    &[0; 7][..length.wrapping_neg() % 8]
}

fn encode_block(data: &mut Vec<u8>, block: &[u8]) {
    data.extend_from_slice(&(block.len() as u32).to_le_bytes());
    data.extend_from_slice(block);
}

fn encode_modules(data: &mut Vec<u8>, modules: &[Module]) {
    data.extend_from_slice(&(modules.len() as u32).to_le_bytes());
    for module in modules {
        encode_block(data, &rharbour_bytecode::encode(module));
    }
}

/// The attached data of a program with the footer.
fn encode(image: &Image) -> Vec<u8> {
    let mut data = Vec::new();
    for text in [&image.entry, &image.gt] {
        encode_block(&mut data, text.as_deref().unwrap_or_default().as_bytes());
    }
    data.extend_from_slice(&(image.own as u32).to_le_bytes());
    encode_modules(&mut data, &image.modules);
    data.extend_from_slice(padding(data.len()));
    let length = data.len() as u64;
    data.extend_from_slice(&length.to_le_bytes());
    data.extend_from_slice(MAGIC);
    data.extend_from_slice(&VERSION.to_le_bytes());
    data
}

/// Reads the parts of attached data one after another.
struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, count: usize) -> io::Result<&'a [u8]> {
        if count > self.0.len() {
            return Err(damaged());
        }
        let (head, rest) = self.0.split_at(count);
        self.0 = rest;
        Ok(head)
    }

    fn number(&mut self) -> io::Result<usize> {
        let bytes = self.take(4)?.try_into().map_err(|_| damaged())?;
        Ok(u32::from_le_bytes(bytes) as usize)
    }

    fn block(&mut self) -> io::Result<&'a [u8]> {
        let length = self.number()?;
        self.take(length)
    }

    fn text(&mut self) -> io::Result<Option<String>> {
        let text = std::str::from_utf8(self.block()?).map_err(|_| damaged())?;
        Ok((!text.is_empty()).then(|| text.to_string()))
    }

    fn modules(&mut self) -> io::Result<Vec<Module>> {
        let count = self.number()?;
        let mut modules = Vec::new();
        for _ in 0..count {
            let module = rharbour_bytecode::decode(self.block()?).map_err(|_| damaged())?;
            rharbour_bytecode::verify(&module).map_err(|_| damaged())?;
            modules.push(module);
        }
        Ok(modules)
    }
}

fn decode(data: &[u8]) -> io::Result<Image> {
    let mut reader = Reader(data);
    let entry = reader.text()?;
    let gt = reader.text()?;
    let own = reader.number()?;
    let modules = reader.modules()?;
    if own == 0 || own > modules.len() {
        return Err(damaged());
    }
    Ok(Image {
        modules,
        own,
        entry,
        gt,
    })
}

/// Writes a library: the compiled modules of a project with `-hblib`.
pub fn write_library(path: &Path, modules: &[Module]) -> io::Result<()> {
    let mut data = LIBRARY_MAGIC.to_vec();
    data.extend_from_slice(&LIBRARY_VERSION.to_le_bytes());
    encode_modules(&mut data, modules);
    std::fs::write(path, data)
}

/// Reads the modules of a library.
pub fn read_library(path: &Path) -> io::Result<Vec<Module>> {
    let invalid = |text: &str| io::Error::new(io::ErrorKind::InvalidData, text.to_string());
    let data = std::fs::read(path)?;
    let mut reader = Reader(&data);
    if reader.take(6).ok() != Some(LIBRARY_MAGIC) {
        return Err(invalid("not an rHarbour library"));
    }
    if reader.take(2).ok() != Some(&LIBRARY_VERSION.to_le_bytes()) {
        return Err(invalid("the library is from another version of rHarbour"));
    }
    reader
        .modules()
        .map_err(|_| invalid("the library is damaged or from another version of rHarbour"))
}

/// Reads the program attached to an executable, if there is one.
fn read(file: &mut File) -> io::Result<Option<Image>> {
    let end = match signature(file)? {
        Some(signature) => signature.start,
        None => file.seek(SeekFrom::End(0))?,
    };
    if end < FOOTER {
        return Ok(None);
    }
    let footer: [u8; FOOTER as usize] = read_at(file, end - FOOTER)?;
    let (length, magic) = footer.split_at(8);
    if magic[..6] != *MAGIC {
        return Ok(None);
    }
    let length = u64::from_le_bytes(length.try_into().map_err(|_| damaged())?);
    if magic[6..] != VERSION.to_le_bytes() || length > end - FOOTER {
        return Err(damaged());
    }
    file.seek(SeekFrom::Start(end - FOOTER - length))?;
    let mut data = Vec::new();
    file.take(length).read_to_end(&mut data)?;
    decode(&data).map(Some)
}

/// The program attached to the running executable, if there is one.
pub fn attached() -> io::Result<Option<Image>> {
    // Without access to its own file this is the plain compiler.
    let Ok(mut file) = std::env::current_exe().and_then(File::open) else {
        return Ok(None);
    };
    read(&mut file)
}

/// The running executable without a signature, which would not be valid
/// for the new file.
fn runtime() -> io::Result<Vec<u8>> {
    let mut file = File::open(std::env::current_exe()?)?;
    let signature = signature(&mut file)?;
    let mut image = Vec::new();
    file.seek(SeekFrom::Start(0))?;
    file.read_to_end(&mut image)?;
    if let Some(Signature { entry, start }) = signature {
        image.truncate(start as usize);
        let entry = entry as usize;
        image
            .get_mut(entry..entry + 8)
            .ok_or_else(damaged)?
            .fill(0);
    }
    Ok(image)
}

/// Writes an executable with the program `linked`. The file appears only
/// when it is complete.
pub fn write(path: &Path, linked: &Image) -> io::Result<()> {
    let image = runtime()?;
    let mut name = path.as_os_str().to_os_string();
    name.push(format!(".{}.tmp", std::process::id()));
    let temporary = PathBuf::from(name);
    let result = (|| {
        let mut file = File::create(&temporary)?;
        file.write_all(&image)?;
        file.write_all(padding(image.len()))?;
        file.write_all(&encode(linked))?;
        drop(file);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&temporary)?.permissions().mode();
            // Whoever may read the file may also run it.
            let mode = mode | (mode & 0o444) >> 2;
            std::fs::set_permissions(&temporary, std::fs::Permissions::from_mode(mode))?;
        }
        std::fs::rename(&temporary, path)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn program() -> Image {
        Image {
            modules: rharbour_compiler::library(),
            own: 2,
            entry: Some("START".into()),
            gt: None,
        }
    }

    fn data() -> Vec<u8> {
        let mut data = encode(&program());
        data.truncate(data.len() - FOOTER as usize);
        data
    }

    #[test]
    fn modules_survive_encoding() {
        let library = rharbour_compiler::library();
        let decoded = decode(&data()).unwrap();
        assert_eq!((decoded.own, decoded.gt), (2, None));
        assert_eq!(decoded.entry.as_deref(), Some("START"));
        assert_eq!(decoded.modules.len(), library.len());
        for (a, b) in decoded.modules.iter().zip(&library) {
            assert_eq!(rharbour_bytecode::encode(a), rharbour_bytecode::encode(b));
        }
    }

    #[test]
    fn truncated_data_is_damaged() {
        let data = data();
        for length in [0, 3, 6, 100, data.len() / 2] {
            assert!(decode(&data[..length]).is_err(), "{length}");
        }
    }

    /// A PE header with a signature behind the attached data, as signtool
    /// leaves it.
    #[test]
    fn program_is_found_before_a_signature() {
        let mut image = vec![0u8; 0x200];
        image[..2].copy_from_slice(b"MZ");
        image[0x3C] = 0x80;
        image[0x80..0x84].copy_from_slice(b"PE\0\0");
        image[0x98..0x9A].copy_from_slice(&0x20Bu16.to_le_bytes());
        image.extend(encode(&program()));
        let path = std::env::temp_dir().join(format!("rharbour-exe-{}", std::process::id()));
        let check = |image: &[u8]| {
            std::fs::write(&path, image).unwrap();
            read(&mut File::open(&path).unwrap()).unwrap().is_some()
        };
        let plain = check(&image);
        let start = (image.len() as u32).to_le_bytes();
        image.extend([0xAA; 64]);
        let unknown = check(&image);
        image[0x98 + 112 + 32..][..4].copy_from_slice(&start);
        let signed = check(&image);
        std::fs::remove_file(&path).ok();
        assert_eq!((plain, unknown, signed), (true, false, true));
    }
}

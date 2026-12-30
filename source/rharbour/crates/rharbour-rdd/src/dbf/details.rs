//! Details of records and fields: `DbRecordInfo()`, the memo part of
//! `DbFieldInfo()`, `DbFileGet()` and `DbFilePut()` (`hb_dbfRecInfo()`,
//! `hb_dbfGetValueFile()`, `hb_fptGetValueFile()` and their counterparts).

use super::*;
use std::io::{Seek, SeekFrom};

#[cfg(unix)]
fn handle_of(file: &File) -> i64 {
    use std::os::fd::AsRawFd;
    i64::from(file.as_raw_fd())
}

#[cfg(windows)]
fn handle_of(file: &File) -> i64 {
    use std::os::windows::io::AsRawHandle;
    file.as_raw_handle() as i64
}

impl Area {
    /// `DBRI_LOCKED`: as in Clipper, a lock of the whole file does not
    /// count.
    pub fn record_locked(&self, rec_no: u32) -> bool {
        !self.shared || self.is_locked(rec_no)
    }

    /// `DBI_FILEHANDLE` and `DBI_MEMOHANDLE`: the handle of the system.
    pub fn file_handle(&self) -> i64 {
        self.handle_given.set(true);
        handle_of(&self.file)
    }

    pub fn memo_handle(&self) -> i64 {
        self.memo.as_ref().map_or(-1, |m| handle_of(m.file_ref()))
    }

    /// `DBI_TABLETYPE` (`DB_DBF_*`).
    pub fn table_type(&self) -> i64 {
        match self.table_type {
            TableType::Std => 1,
            TableType::DbaseIv => 2,
            TableType::Vfp => 3,
        }
    }

    /// `DBI_VALIDBUFFER` and `DBI_POSITIONED`.
    pub fn buffer_valid(&self) -> bool {
        self.valid
    }

    pub fn is_positioned(&self) -> bool {
        self.positioned
    }

    /// `DBI_TTS_INCOMPLETE`: the mark of a transaction in the header.
    pub fn in_transaction(&self) -> bool {
        self.header[14] != 0
    }

    pub fn set_transaction(&mut self, on: bool) -> Result<()> {
        if self.readonly {
            return Ok(());
        }
        self.header[14] = u8::from(on);
        self.write_header()
    }

    /// `DBRI_UPDATED`: the record waits to be written.
    pub fn record_changed(&self, rec_no: u32) -> bool {
        rec_no == self.rec_no && self.changed
    }

    /// `DBRI_ENCRYPTED`.
    pub fn record_encrypted(&mut self) -> Result<bool> {
        self.ensure_record()?;
        Ok(self.rec_encrypted)
    }

    /// The field keeps its value in the memo file.
    pub fn in_memo_file(&self, index: usize) -> bool {
        self.fields[index].kind.is_memo() && self.memo.is_some()
    }

    /// `DBS_BLOB_POINTER`: the block number of a memo field.
    pub fn memo_pointer(&mut self, index: usize) -> Result<u32> {
        self.ensure_record()?;
        self.memo_block_of(index)
    }

    /// `DBS_BLOB_LEN`.
    pub fn memo_bytes(&mut self, index: usize) -> Result<u32> {
        let block = self.memo_pointer(index)?;
        Ok(self.memo.as_mut().map_or(0, |m| m.memo_len(block)))
    }

    /// `DBS_BLOB_OFFSET`.
    pub fn memo_offset(&mut self, index: usize) -> Result<u64> {
        let block = self.memo_pointer(index)?;
        Ok(self.memo.as_ref().map_or(0, |m| m.data_offset(block)))
    }

    /// `DBS_BLOB_TYPE`.
    pub fn memo_letter(&mut self, index: usize) -> Result<&'static str> {
        let block = self.memo_pointer(index)?;
        let vfp = self.table_type == TableType::Vfp;
        Ok(self.memo.as_mut().map_or("U", |m| m.type_letter(block, vfp)))
    }

    fn outer_file_error(&self, sub_code: u16, file: &[u8], error: &std::io::Error, flags: u8) -> RtError {
        self.error(eg_code(sub_code), sub_code, Some(file), rfs::dos_error(error), flags)
    }

    /// `DbFileGet()`: writes the bytes of a field to a file, at its end
    /// with `append`.
    pub fn field_to_file(
        &mut self,
        index: usize,
        file: &[u8],
        append: bool,
        runtime: &'static Codepage,
    ) -> Result<()> {
        self.ensure_record()?;
        let memo = self.in_memo_file(index);
        // Errors of the memo driver cannot be defaulted.
        let allow = if memo { 0 } else { flags::CAN_DEFAULT };
        if !memo && self.fields[index].kind != FieldType::String {
            return Err(self.error(gen::DATATYPE, edbf::DATATYPE, None, 0, flags::CAN_DEFAULT));
        }
        let name = rfs::with_defaults(file, runtime);
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create(true).truncate(!append);
        let mut target = match options.open(rfs::os_path(&name, runtime)) {
            Ok(target) => target,
            Err(error) => {
                let sub_code = if append { edbf::OPEN_DBF } else { edbf::CREATE_DBF };
                return Err(self.outer_file_error(sub_code, file, &error, allow));
            }
        };
        let data = if memo {
            let block = self.memo_block_of(index)?;
            match self.memo.as_mut().expect("memo file").raw(block) {
                Ok((_, data)) => data,
                Err(error) => return Err(self.memo_error(error, 0)),
            }
        } else {
            let field = &self.fields[index];
            self.record[field.offset..field.offset + usize::from(field.len)].to_vec()
        };
        let written = target.seek(SeekFrom::End(0)).and_then(|_| target.write_all(&data));
        written.map_err(|error| self.outer_file_error(edbf::WRITE, file, &error, allow))
    }

    /// `DbFilePut()`: the contents of a file into a field. Returns
    /// `false` when there is no record to write to.
    pub fn field_from_file(
        &mut self,
        index: usize,
        file: &[u8],
        runtime: &'static Codepage,
    ) -> Result<bool> {
        self.ensure_record()?;
        if !self.positioned {
            return Ok(false);
        }
        if !self.changed {
            self.go_hot()?;
        }
        self.cold_keys = None;
        let memo = self.in_memo_file(index);
        let allow = if memo { 0 } else { flags::CAN_DEFAULT };
        if !memo && self.fields[index].kind != FieldType::String {
            return Err(self.error(gen::DATATYPE, edbf::DATATYPE, None, 0, flags::CAN_DEFAULT));
        }
        let name = rfs::with_defaults(file, runtime);
        let data = match std::fs::read(rfs::os_path(&name, runtime)) {
            Ok(data) => data,
            Err(error) => return Err(self.outer_file_error(edbf::OPEN_DBF, file, &error, allow)),
        };
        if memo {
            self.store_memo(index, 0, &data, 0)?;
            return Ok(true);
        }
        let field = &self.fields[index];
        let slot = &mut self.record[field.offset..field.offset + usize::from(field.len)];
        let size = data.len().min(slot.len());
        slot[..size].copy_from_slice(&data[..size]);
        slot[size..].fill(b' ');
        Ok(true)
    }

    /// Start of `hb_fptDoPack()` (`DBI_MEMOPACK`): packs only the memo
    /// file, with blocks of `block_size` bytes (0 keeps the size). `None`
    /// when there is nothing to pack.
    pub fn memo_pack_start(&mut self, block_size: u32) -> Result<Option<u32>> {
        self.check_exclusive()?;
        self.go_cold()?;
        if self.memo.is_none() || self.rec_count == 0 {
            return Ok(None);
        }
        self.start_pack_memo(block_size);
        Ok(self.pack_memo.is_some().then_some(self.rec_count))
    }

    /// Moves the memos of the current record to the packed file.
    pub fn memo_pack_record(&mut self) -> Result<()> {
        let result = self.ensure_record().and_then(|()| self.pack_memo_record()).and_then(|()| {
            if self.changed {
                self.write_record()
            } else {
                Ok(())
            }
        });
        if result.is_err() {
            self.drop_pack_memo();
        }
        result
    }

    /// The packed file replaces the memo file.
    pub fn memo_pack_finish(&mut self) -> Result<()> {
        let Some((mut temp, path)) = self.pack_memo.take() else {
            return Ok(());
        };
        let result = self.finish_memo_pack(&mut temp, &path);
        drop(temp);
        let _ = sfs::remove_file(&path);
        result
    }
}

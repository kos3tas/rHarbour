//! Text files as work areas: the transfer drivers `SDF` and `DELIM`.
//!
//! Follows `source/rdd/sdf1.c` and `source/rdd/delim1.c` of xHarbour. A
//! text area either writes records one after another (a file created by
//! `COPY TO … SDF`/`DELIMITED`) or reads them once from the first to the
//! last (`APPEND FROM …`). The record buffer has the layout of a DBF
//! record, so that a record of a table with the same fields can be copied
//! as it is ([`Area::put_record`]).

use super::*;
use rharbour_runtime::EOL;
use std::io::{BufRead, BufReader};

/// `hb_numLength`: digits of an integer field by its size in bytes.
const NUM_LENGTH: [u16; 9] = [0, 4, 6, 8, 11, 13, 16, 18, 20];
/// Length of a timestamp `YYYY-MM-DD hh:mm:ss.ccc` and of its time.
const STAMP_LEN: u16 = 23;
const TIME_LEN: u16 = 12;

/// Extension of text files (`SDF_TABLEEXT`, `DELIM_TABLEEXT`).
const TEXT_EXT: &[u8] = b".txt";

/// `SF_*` flags of one field of SORT.
#[derive(Clone, Copy, Debug)]
pub struct SortField {
    /// 0-based field.
    pub field: usize,
    pub descending: bool,
    pub ignore_case: bool,
}

/// The delimiter of character fields and the field separator of `DELIM`
/// (`DBI_SETDELIMITER`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Delimiters {
    /// 0 for none.
    pub delim: u8,
    pub separator: u8,
}

impl Default for Delimiters {
    fn default() -> Self {
        Delimiters { delim: b'"', separator: b',' }
    }
}

impl Delimiters {
    /// `DELIMITED WITH <text>`: `BLANK`, `PIPE`, `TAB` or the delimiter.
    pub fn from_text(text: &[u8]) -> Self {
        let bare = |separator| Delimiters { delim: 0, separator };
        if text.eq_ignore_ascii_case(b"BLANK") {
            bare(b' ')
        } else if text.eq_ignore_ascii_case(b"PIPE") {
            bare(b'|')
        } else if text.eq_ignore_ascii_case(b"TAB") {
            bare(b'\t')
        } else {
            Delimiters { delim: text.first().copied().unwrap_or(0), ..Self::default() }
        }
    }
}

/// How to open or create a text area.
#[derive(Clone, Copy, Debug)]
pub struct TextParams {
    pub delimiters: Delimiters,
    /// Write the field names as the first line (`RDDI_SETHEADER`).
    pub header: bool,
    /// SET EOF: the file ends with Chr( 26 ).
    pub eof_mark: bool,
}

/// The text side of a work area.
pub(super) struct TextFile {
    /// `None` for `SDF`.
    delimiters: Option<Delimiters>,
    eof_mark: bool,
    /// The reader of a file opened for APPEND FROM.
    reader: Option<BufReader<File>>,
    /// The fields kept their type and length (`fTransRec`).
    same_fields: bool,
}

/// `hb_delimNextChar()`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Next {
    Byte(u8),
    Eol,
    Eof,
}

impl TextFile {
    /// The next character; any line end counts and Chr( 26 ) is skipped.
    fn next(&mut self) -> Next {
        let Some(reader) = &mut self.reader else {
            return Next::Eof;
        };
        let mut byte = || -> Option<u8> { reader.fill_buf().ok()?.first().copied() };
        let Some(ch) = byte() else {
            return Next::Eof;
        };
        reader.consume(1);
        match ch {
            b'\r' | b'\n' => {
                let other = if ch == b'\r' { b'\n' } else { b'\r' };
                if reader.fill_buf().ok().and_then(|b| b.first()) == Some(&other) {
                    reader.consume(1);
                }
                Next::Eol
            }
            0x1A => self.next(),
            _ => Next::Byte(ch),
        }
    }
}

/// Whether a driver transfers text files (`RDT_TRANSFER`).
pub fn is_text_driver(driver: &str) -> bool {
    driver == "SDF" || driver == "DELIM"
}

/// The name of a text file with the default `.txt` extension.
pub fn text_file_name(name: &[u8]) -> Vec<u8> {
    let mut full = name.to_vec();
    if split_name(name).2.is_none() {
        full.extend_from_slice(TEXT_EXT);
    }
    full
}

/// `hb_sdfAddField()` and `hb_delimAddField()`: the field as text;
/// `false` when it changed.
fn text_field(field: &mut Field) -> bool {
    let (kind, len) = match field.kind {
        FieldType::String => (FieldType::String, field.len),
        FieldType::Logical => (FieldType::Logical, 1),
        FieldType::Date => (FieldType::Date, 8),
        // A float counts as a number, the bytes are the same.
        FieldType::Long | FieldType::Float => {
            field.kind = FieldType::Long;
            (FieldType::Long, field.len)
        }
        FieldType::Integer | FieldType::Currency => {
            let len = NUM_LENGTH.get(usize::from(field.len)).copied().unwrap_or(20);
            (FieldType::Long, len + u16::from(field.dec != 0))
        }
        FieldType::Double => (FieldType::Long, 20),
        FieldType::Time => (FieldType::Timestamp, TIME_LEN),
        FieldType::Timestamp | FieldType::ModTime => (FieldType::Timestamp, STAMP_LEN),
        // Unknown to the text drivers of xHarbour (`HB_FT_NONE`): the
        // field is left out and reads as NIL.
        FieldType::DateTime => (FieldType::DateTime, 0),
        _ => (FieldType::Memo, 0),
    };
    let same = kind == field.kind && len == field.len && !matches!(kind, FieldType::Timestamp | FieldType::DateTime);
    field.kind = kind;
    field.len = len;
    same
}

/// `hb_dateTimeStampStr()` and `hb_timeStampStr()`.
fn stamp_text(julian: i32, millis: i32, len: u16) -> Vec<u8> {
    let time = date::time_str(millis);
    let mut text = Vec::with_capacity(usize::from(STAMP_LEN));
    if len == STAMP_LEN {
        let (year, month, day) = if julian > 0 { date::decode(julian) } else { (0, 0, 0) };
        text.extend_from_slice(format!("{year:04}-{month:02}-{day:02} ").as_bytes());
    }
    text.extend_from_slice(&time[..2]);
    text.push(b':');
    text.extend_from_slice(&time[2..4]);
    text.push(b':');
    text.extend_from_slice(&time[4..]);
    text
}

/// `hb_dateTimeStampStrGet()`: the timestamp of `YYYY-MM-DD hh:mm:ss.ccc`,
/// empty when the text is something else.
fn stamp_value(text: &[u8]) -> Value {
    let number = |range: std::ops::Range<usize>| -> Option<i64> {
        let digits = text.get(range)?;
        digits.iter().try_fold(0i64, |n, b| {
            b.is_ascii_digit().then(|| n * 10 + i64::from(b - b'0'))
        })
    };
    let julian = match (number(0..4), number(5..7), number(8..10)) {
        (Some(year), Some(month), Some(day)) => date::encode(year, month, day),
        _ => 0,
    };
    let millis = match (number(11..13), number(14..16)) {
        (Some(hour), Some(minute)) => date::time_encode(
            hour,
            minute,
            number(17..19).unwrap_or(0),
            number(20..23).unwrap_or(0),
        ),
        _ => 0,
    };
    Value::Timestamp { julian, millis }
}

impl Area {
    /// Creates a text file to write (`hb_sdfCreate()`, `hb_delimCreate()`)
    /// or opens one to read (`hb_sdfOpen()`, `hb_delimOpen()`). The fields
    /// come from the caller, a text file does not know them.
    pub fn text(
        driver: &'static str,
        number: u16,
        alias: String,
        params: &OpenParams,
        specs: &[FieldSpec],
        text: &TextParams,
        create: bool,
    ) -> Result<Area> {
        let fields = parse_specs(specs, if create { "DBCREATE" } else { "DBUSEAREA" })?;
        let file_name = rfs::with_defaults(&text_file_name(params.name), params.runtime);
        let path = rfs::os_path(&file_name, params.runtime);
        let (gen_code, sub_code) = if create {
            (gen::CREATE, edbf::CREATE_DBF)
        } else {
            (gen::OPEN, edbf::OPEN_DBF)
        };
        let failed = |os_code: u16| {
            driver_error(
                driver,
                gen_code,
                sub_code,
                Some(&file_name),
                os_code,
                flags::CAN_RETRY | flags::CAN_DEFAULT,
            )
        };
        let mut options = OpenOptions::new();
        options.read(true).write(create).create(create);
        rfs::share_mode(
            &mut options,
            if create {
                fo::READWRITE | fo::EXCLUSIVE
            } else {
                fo::READ | fo::DENYNONE
            },
        );
        let file = options.open(&path).map_err(|e| failed(os_error(&e)))?;
        if !flock::share_lock(&file, create) {
            return Err(failed(if create { ACCESS_DENIED } else { SHARING_VIOLATION }));
        }
        let reader = if create {
            file.set_len(0).map_err(|e| failed(os_error(&e)))?;
            None
        } else {
            let source = file.try_clone().map_err(|e| failed(os_error(&e)))?;
            Some(BufReader::with_capacity(0x10000, source))
        };
        let open = OpenParams {
            shared: !create,
            readonly: !create,
            memo: params.memo.clone(),
            ..*params
        };
        let full = full_path(&path);
        let mut area = Area::new(driver, number, alias, file, file_name.clone(), full, &open);
        let mut same_fields = true;
        for mut field in fields {
            same_fields &= text_field(&mut field);
            field.offset = usize::from(area.record_len);
            area.record_len = area.record_len.saturating_add(field.len);
            area.fields.push(field);
        }
        area.record = vec![b' '; usize::from(area.record_len)];
        area.valid = true;
        area.text = Some(Box::new(TextFile {
            delimiters: (driver == "DELIM").then_some(text.delimiters),
            eof_mark: text.eof_mark,
            reader,
            same_fields,
        }));
        if create {
            area.rec_no = 1;
            area.eof = true;
            if text.header {
                area.text_header()?;
            }
        }
        Ok(area)
    }

    pub fn is_text(&self) -> bool {
        self.text.is_some()
    }

    fn unsupported(&self) -> RtError {
        self.error(gen::UNSUPPORTED, edbf::UNSUPPORTED, None, 0, 0)
    }

    /// Operations a text file does not have.
    pub(super) fn check_table(&self) -> Result<()> {
        if self.is_text() {
            Err(self.unsupported())
        } else {
            Ok(())
        }
    }

    fn text_write(&mut self, data: &[u8]) -> Result<()> {
        self.file.write_all(data).map_err(|e| {
            self.error(gen::WRITE, edbf::WRITE, Some(&self.file_name), os_error(&e), 0)
        })
    }

    /// `hb_delimWriteHeader()`.
    fn text_header(&mut self) -> Result<()> {
        let Some(marks) = self.text.as_ref().and_then(|t| t.delimiters) else {
            return Ok(());
        };
        let mut line = Vec::new();
        for (n, field) in self.fields.iter().enumerate() {
            if n > 0 {
                line.push(marks.separator);
            }
            line.push(marks.delim);
            line.extend_from_slice(field.name.as_bytes());
            line.push(marks.delim);
        }
        line.extend_from_slice(EOL.as_bytes());
        self.text_write(&line)
    }

    /// `hb_sdfGoTo()`: forward only, in a file that is read.
    pub(super) fn text_goto(&mut self, rec_no: u32) -> Result<()> {
        if !self.readonly || rec_no < self.rec_no {
            return Err(self.unsupported());
        }
        while self.rec_no < rec_no && self.positioned {
            self.rec_no += 1;
            self.text_read();
        }
        Ok(())
    }

    /// `hb_sdfGoTop()`: only before the first record was left.
    pub(super) fn text_go_top(&mut self) -> Result<()> {
        self.text_go_cold()?;
        self.top = true;
        self.bottom = false;
        match self.rec_no {
            1 => Ok(()),
            0 if self.readonly => {
                self.rec_no = 1;
                self.text_read();
                Ok(())
            }
            _ => Err(self.unsupported()),
        }
    }

    /// `hb_sdfSkipRaw()`.
    pub(super) fn text_skip(&mut self, count: i64) -> Result<()> {
        self.text_go_cold()?;
        if count != 1 || !self.readonly {
            return Err(self.unsupported());
        }
        if self.positioned {
            self.rec_no += 1;
            self.text_read();
        }
        Ok(())
    }

    pub(super) fn text_append(&mut self) -> Result<()> {
        self.text_go_cold()?;
        if self.readonly {
            return Err(self.error(gen::READONLY, edbf::READONLY, None, 0, 0));
        }
        self.changed = true;
        self.rec_count += 1;
        self.rec_no = self.rec_count;
        self.eof = false;
        self.positioned = true;
        self.record.fill(b' ');
        Ok(())
    }

    /// `hb_sdfGoCold()` and `hb_delimGoCold()`: writes the record.
    pub(super) fn text_go_cold(&mut self) -> Result<()> {
        if !self.changed {
            return Ok(());
        }
        let marks = self.text.as_ref().and_then(|t| t.delimiters);
        let mut line = match marks {
            Some(marks) => self.delim_line(marks),
            None => self.record[1..].to_vec(),
        };
        line.extend_from_slice(EOL.as_bytes());
        self.text_write(&line)?;
        self.changed = false;
        Ok(())
    }

    pub(super) fn text_close(&mut self) -> Result<()> {
        self.text_go_cold()?;
        if !self.readonly && self.text.as_ref().is_some_and(|t| t.eof_mark) {
            self.text_write(&[0x1A])?;
        }
        Ok(())
    }

    /// `hb_delimEncodeBuffer()`.
    fn delim_line(&self, marks: Delimiters) -> Vec<u8> {
        let mut line = Vec::with_capacity(self.record.len() + self.fields.len() * 3);
        for field in &self.fields {
            let data = &self.record[field.offset..field.offset + usize::from(field.len)];
            if !line.is_empty() {
                line.push(marks.separator);
            }
            match field.kind {
                FieldType::String | FieldType::Timestamp => {
                    let end = data.iter().rposition(|b| *b != b' ').map_or(0, |p| p + 1);
                    if marks.delim != 0 {
                        line.push(marks.delim);
                    }
                    line.extend_from_slice(&data[..end]);
                    if marks.delim != 0 {
                        line.push(marks.delim);
                    }
                }
                FieldType::Logical => {
                    line.push(if matches!(data[0], b'T' | b't' | b'Y' | b'y') { b'T' } else { b'F' })
                }
                FieldType::Date => {
                    if data.iter().any(|b| *b != b' ') {
                        line.extend_from_slice(data);
                    }
                }
                FieldType::Long => match data.iter().position(|b| *b != b' ') {
                    Some(start) => line.extend_from_slice(&data[start..]),
                    None => {
                        line.push(b'0');
                        if field.dec > 0 {
                            line.push(b'.');
                            line.resize(line.len() + usize::from(field.dec), b'0');
                        }
                    }
                },
                // A memo field is left out with its separator.
                _ => {
                    line.pop();
                }
            }
        }
        line
    }

    /// Reads the next record; at the end of the file `eof` is set.
    fn text_read(&mut self) {
        self.record.fill(b' ');
        let mut text = self.text.take().expect("text area");
        self.eof = match text.delimiters {
            Some(marks) => self.delim_read(&mut text, marks),
            None => self.sdf_read(&mut text),
        };
        self.text = Some(text);
        self.positioned = !self.eof;
        self.bof = false;
    }

    /// `hb_sdfReadRecord()`; returns the end of file.
    fn sdf_read(&mut self, text: &mut TextFile) -> bool {
        let mut at = 1;
        loop {
            match text.next() {
                Next::Byte(ch) => {
                    if at < self.record.len() {
                        self.record[at] = ch;
                        at += 1;
                    }
                }
                Next::Eol => return false,
                Next::Eof => return at == 1,
            }
        }
    }

    /// `hb_delimReadRecord()`; returns the end of file.
    fn delim_read(&mut self, text: &mut TextFile, marks: Delimiters) -> bool {
        let mut eof = true;
        let mut ch = Next::Byte(0);
        for index in 0..self.fields.len() {
            let field = &self.fields[index];
            if field.len == 0 && matches!(field.kind, FieldType::Memo | FieldType::DateTime) {
                continue;
            }
            let len = usize::from(field.len);
            let slot = field.offset..field.offset + len;
            ch = text.next();
            if ch != Next::Eof {
                eof = false;
            }
            while ch == Next::Byte(b' ') {
                ch = text.next();
            }
            let quoted = marks.delim != 0 && ch == Next::Byte(marks.delim);
            let stop = if quoted {
                ch = text.next();
                marks.delim
            } else {
                marks.separator
            };
            // Only a stop character ends a text, other fields end also
            // by their length.
            let by_stop = field.kind == FieldType::String
                || (field.kind == FieldType::Timestamp && quoted);
            let mut data = Vec::new();
            while let Next::Byte(byte) = ch {
                if byte == stop || (!by_stop && data.len() >= len) {
                    break;
                }
                if data.len() < len {
                    data.push(byte);
                }
                ch = text.next();
            }
            match field.kind {
                FieldType::Logical => {
                    data = match data.first() {
                        Some(b'T' | b't' | b'Y' | b'y') => b"T".to_vec(),
                        _ => b"F".to_vec(),
                    }
                }
                FieldType::Date if data.len() != 8 || date::from_dtos(&data) == 0 => data.clear(),
                FieldType::Long => {
                    let parsed = parse_number(&data);
                    let number = match parsed.int {
                        Some(int) => Num::Int(int),
                        None => Num::Double(parsed.double),
                    };
                    data = str_buf(number, len as i32, i32::from(field.dec));
                }
                _ => {}
            }
            self.record[slot][..data.len()].copy_from_slice(&data);
            // The rest up to the next separator is ignored.
            while matches!(ch, Next::Byte(byte) if byte != marks.separator) {
                ch = text.next();
            }
            if !matches!(ch, Next::Byte(_)) {
                break;
            }
        }
        while matches!(ch, Next::Byte(_)) {
            ch = text.next();
        }
        eof
    }

    /// The value of a field only text files have; `None` for the fields
    /// a table reads the same way.
    pub(super) fn text_get(&self, index: usize) -> Option<Value> {
        self.text.as_ref()?;
        let field = &self.fields[index];
        match field.kind {
            FieldType::Memo => Some(Value::string("")),
            FieldType::DateTime => Some(Value::Nil),
            FieldType::Timestamp => {
                let at = field.offset;
                Some(stamp_value(&self.record[at..at + usize::from(field.len)]))
            }
            _ => None,
        }
    }

    /// Stores a value into a field only text files have: `None` for the
    /// fields a table writes the same way.
    pub(super) fn text_put(&mut self, index: usize, value: &Value) -> Option<Result<()>> {
        self.text.as_ref()?;
        let field = &self.fields[index];
        let len = field.len;
        let at = field.offset;
        match (field.kind, value) {
            (FieldType::Memo | FieldType::DateTime, _) => Some(Ok(())),
            (FieldType::Timestamp, Value::Date(_) | Value::Timestamp { .. }) => {
                let (julian, millis) = match value {
                    Value::Timestamp { julian, millis } => (*julian, *millis),
                    Value::Date(julian) => (*julian, 0),
                    _ => unreachable!(),
                };
                let text = stamp_text(julian, millis, len);
                self.record[at..at + text.len()].copy_from_slice(&text);
                Some(Ok(()))
            }
            (FieldType::Timestamp, _) => {
                Some(Err(self.field_error(edbf::DATATYPE, index, flags::CAN_DEFAULT)))
            }
            _ => None,
        }
    }

    // ----- copying records ----------------------------------------------

    /// Whether records can go to `target` as they are (`hb_dbfTrans()`,
    /// `hb_sdfTrans()`): the same fields, the same code page, no memo.
    pub fn same_records(&self, target: &Area) -> bool {
        let raw = |area: &Area| match &area.text {
            Some(text) => text.same_fields,
            None => true,
        };
        let text = self.is_text() || target.is_text();
        let kind = |field: &Field| match field.kind {
            FieldType::Float if text => FieldType::Long,
            kind => kind,
        };
        !self.has_memo
            && raw(self)
            && raw(target)
            && std::ptr::eq(self.codepage, target.codepage)
            && self.record_len == target.record_len
            && self.fields.len() == target.fields.len()
            && self.fields.iter().zip(&target.fields).all(|(a, b)| {
                a.name == b.name && kind(a) == kind(b) && a.len == b.len && a.dec == b.dec
            })
    }

    /// `SELF_GETREC()`: the bytes of the current record with the deleted
    /// mark.
    pub fn record_bytes(&mut self) -> Result<Vec<u8>> {
        self.ensure_record()?;
        Ok(self.record.clone())
    }

    /// `SELF_PUTREC()`: replaces the current record, which must have the
    /// same layout.
    pub fn put_record(&mut self, record: &[u8]) -> Result<()> {
        self.ensure_record()?;
        if !self.positioned || record.len() != self.record.len() {
            return Ok(());
        }
        if self.is_text() {
            self.record[1..].copy_from_slice(&record[1..]);
            return Ok(());
        }
        if !self.changed {
            self.go_hot()?;
        }
        self.cold_keys = None;
        self.record.copy_from_slice(record);
        self.deleted = self.record[0] == b'*';
        Ok(())
    }

    /// Translates the text fields of a record of this table into another
    /// code page (`hb_dbfTranslateRec()`).
    pub fn translate_record(&self, record: &mut [u8], from: &'static Codepage, to: &'static Codepage) {
        if std::ptr::eq(from, to) {
            return;
        }
        for field in &self.fields {
            if field.kind == FieldType::String && !field.binary {
                let slot = &mut record[field.offset..field.offset + usize::from(field.len)];
                let text = codepage::translate(slot, from, to);
                let n = text.len().min(slot.len());
                slot[..n].copy_from_slice(&text[..n]);
            }
        }
    }

    /// `hb_dbQSortIsLess()`: compares two records by the bytes of the
    /// sort fields. Memo fields do not count.
    pub fn compare_records(&self, a: &[u8], b: &[u8], keys: &[SortField]) -> std::cmp::Ordering {
        use std::cmp::Ordering;
        for key in keys {
            let field = &self.fields[key.field];
            let slot = field.offset..field.offset + usize::from(field.len);
            let (a, b) = (&a[slot.clone()], &b[slot]);
            let order = match field.kind {
                kind if kind.is_memo() => Ordering::Equal,
                FieldType::Logical => {
                    let truth = |v: &[u8]| matches!(v[0], b'T' | b't' | b'Y' | b'y');
                    truth(a).cmp(&truth(b))
                }
                _ if key.ignore_case => a.to_ascii_uppercase().cmp(&b.to_ascii_uppercase()),
                _ => a.cmp(b),
            };
            match order {
                Ordering::Equal => continue,
                order if key.descending => return order.reverse(),
                order => return order,
            }
        }
        Ordering::Equal
    }

    pub fn has_memo(&self) -> bool {
        self.has_memo
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delimiters() {
        assert_eq!(Delimiters::from_text(b"blank"), Delimiters { delim: 0, separator: b' ' });
        assert_eq!(Delimiters::from_text(b"'x"), Delimiters { delim: b'\'', separator: b',' });
        assert_eq!(Delimiters::from_text(b""), Delimiters { delim: 0, separator: b',' });
    }

    #[test]
    fn timestamps() {
        let text = stamp_text(date::encode(2026, 12, 22), 3_723_004, STAMP_LEN);
        assert_eq!(text, b"2026-12-22 01:02:03.004");
        assert_eq!(
            stamp_value(&text),
            Value::Timestamp { julian: date::encode(2026, 12, 22), millis: 3_723_004 }
        );
        assert_eq!(stamp_text(0, 0, STAMP_LEN), b"0000-00-00 00:00:00.000");
        assert_eq!(stamp_text(0, 60_000, TIME_LEN), b"00:01:00.000");
    }
}

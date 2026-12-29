//! __CopyFile() of `COPY FILE` (`source/rtl/copyfile.c`): its errors can
//! be retried, so the VM runs it.

use crate::db::DbFn;
use crate::launch::Outcome;
use crate::{Fault, Vm};
use rharbour_runtime::error::{flags, gen};
use rharbour_runtime::fs as rfs;
use rharbour_runtime::{RtError, Value};
use std::io::{Read, Write};

pub(crate) const FUNCTIONS: &[(&str, DbFn)] = &[("__COPYFILE", Vm::copy_file)];

impl Vm {
    /// Launches error 2012 (2016 for a write) of a file; whether to try
    /// again.
    fn file_error(
        &mut self,
        gen_code: u16,
        sub_code: u16,
        name: &[u8],
        error: &std::io::Error,
        out: &mut dyn Write,
    ) -> Result<bool, Fault> {
        let mut error_object = RtError::base(gen_code, sub_code, "", &[])
            .with_flags(flags::CAN_DEFAULT | flags::CAN_RETRY);
        error_object.os_code = rfs::dos_error(error).into();
        error_object.file_name = String::from_utf8_lossy(name).into();
        let outcome = self.launch_error(error_object, None, out).map_err(Fault::Unwind)?;
        Ok(matches!(outcome, Outcome::Retry))
    }

    /// __CopyFile( cSource, cTarget [, bBlock] ): the source is looked
    /// for in SET DEFAULT and SET PATH; the block runs for each piece
    /// copied. NIL when copied, .F. otherwise.
    fn copy_file(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let (Some(Value::String(source, _)), Some(Value::String(target, _))) =
            (args.first(), args.get(1))
        else {
            return Err(RtError::base(gen::ARG, 2010, "__COPYFILE", &args[..args.len().min(2)]).into());
        };
        let block = args.get(2).cloned();
        let page = self.settings.codepage;
        let source_name = rfs::find_on_path(source, page).unwrap_or_else(|| source.to_vec());
        let mut input = loop {
            match std::fs::File::open(rfs::os_path(&source_name, page)) {
                Ok(file) => break file,
                Err(e) => {
                    if !self.file_error(gen::OPEN, 2012, source, &e, out)? {
                        return Ok(Value::Logical(false));
                    }
                }
            }
        };
        let mut output = loop {
            match std::fs::File::create(rfs::os_path(target, page)) {
                Ok(file) => break file,
                Err(e) => {
                    if !self.file_error(gen::CREATE, 2012, target, &e, out)? {
                        return Ok(Value::Logical(false));
                    }
                }
            }
        };
        let mut buffer = vec![0u8; 8192];
        loop {
            let read = match input.read(&mut buffer) {
                Ok(0) => break,
                Ok(n) => n,
                Err(_) => break,
            };
            loop {
                match output.write_all(&buffer[..read]) {
                    Ok(()) => break,
                    Err(e) => {
                        if !self.file_error(gen::WRITE, 2016, target, &e, out)? {
                            return Ok(Value::Logical(false));
                        }
                    }
                }
            }
            if let Some(Value::Block(block)) = &block {
                let chunk = Value::string(&buffer[..read]);
                self.call_block(None, *block, &[chunk], out).map_err(Fault::Unwind)?;
            }
        }
        // The copy keeps the time of the source.
        if let Ok(time) = input.metadata().and_then(|m| m.modified()) {
            let _ = output.set_modified(time);
        }
        Ok(Value::Nil)
    }
}

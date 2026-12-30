//! Calls whose target is known only at run time: `HB_ExecFromArray()` of
//! xHarbour (`source/vm/eval.c`), `hb_IsFunction()` and `hb_ForNext()` of
//! Harbour, `RAScan()` and `hb_WAEval()`.

use crate::db::DbFn;
use crate::{Fault, Target, Vm};
use rharbour_runtime::error::gen;
use rharbour_runtime::rtl::param_errors;
use rharbour_runtime::{RtError, Value};
use std::io::Write;
use std::rc::Rc;

pub(crate) const FUNCTIONS: &[(&str, DbFn)] = &[
    ("HB_EXECFROMARRAY", Vm::exec_from_array),
    ("DO", Vm::do_call),
    ("HB_MLEVAL", Vm::ml_eval),
    ("HB_ISFUNCTION", Vm::is_function),
    ("__DYNSISFUN", Vm::is_function),
    ("HB_FORNEXT", Vm::for_next),
    ("RASCAN", Vm::rascan),
    ("HB_RASCAN", Vm::rascan),
    ("HB_WAEVAL", Vm::wa_eval),
    ("HB_LIBDO", Vm::lib_do),
    ("HB_THREADONCE", Vm::thread_once),
    ("HB_MUTEXCREATE", Vm::mutex_create),
    ("HB_MUTEXLOCK", Vm::mutex_lock),
    ("HB_MUTEXUNLOCK", Vm::mutex_unlock),
    ("HB_MTVM", Vm::mt_vm),
    ("HB_FIELDGET", Vm::hb_field_get),
    ("HB_FIELDPUT", Vm::hb_field_put),
];

fn integer(args: &[Value], index: usize) -> Option<i64> {
    args.get(index).and_then(Value::param_num).map(|n| n as i64)
}

impl Vm {
    /// Whether a function of this name can be called; does not add the name
    /// to the symbols.
    fn callable(&self, name: &str) -> bool {
        self.symbol_ids
            .get(name)
            .is_some_and(|&id| !matches!(self.symbols[id as usize].target, Target::Undefined))
    }

    pub(crate) fn is_function(&mut self, args: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        Ok(Value::Logical(match args.first() {
            Some(Value::String(name, _)) => self.callable(&upper(name)),
            Some(Value::Func(id)) => {
                !matches!(self.symbols[*id as usize].target, Target::Undefined)
            }
            _ => false,
        }))
    }

    /// hb_MLEval( cText, bBlock, [nWidth], [nTab], [lWrap], [nPos], [@nRow],
    /// [@nCol] ): calls the block with each line of a text and whether the
    /// line was broken by its width; the count of lines. `nRow` and `nCol`
    /// receive the place of byte `nPos`.
    fn ml_eval(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let width = integer(args, 2).unwrap_or(79);
        let (mut count, mut row, mut col) = (0, 0, 0);
        if let (Some(Value::String(text, _)), Some(Value::Block(block)), 1..) = (args.first(), args.get(1), width) {
            let tab = integer(args, 3).unwrap_or(4);
            let wrap = !matches!(args.get(4), Some(Value::Logical(false)));
            let found = rharbour_runtime::rtl::memo::split_lines(
                text,
                width as usize,
                usize::try_from(tab).unwrap_or(usize::MAX),
                wrap,
                integer(args, 5).unwrap_or(0),
            );
            (count, row, col) = (found.lines.len(), found.row, found.col);
            for (line, soft) in found.lines {
                self.call_block(None, *block, &[Value::string(line), Value::Logical(soft)], out)?;
            }
        }
        self.set_ref_arg(6, Value::int_push(row as i64));
        self.set_ref_arg(7, Value::int_push(col as i64));
        Ok(Value::int_push(count as i64))
    }

    /// Do( xFunction, [xArg, ...] ): calls a function by its name, by
    /// `@Name()` or a block, variables by reference stay so; error 3012
    /// for a value of another type.
    fn do_call(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let raw = self.raw_args();
        match args.first() {
            Some(Value::Block(block)) => Ok(self.call_block(None, *block, &raw[1..], out)?),
            Some(Value::String(name, _)) if !self.callable(&upper(name)) => {
                let name = String::from_utf8_lossy(name).into_owned();
                Err(RtError::base(gen::NOFUNC, 1001, name, &args[1..]).into())
            }
            Some(Value::String(name, _)) => self.call_named(&upper(name), &raw[1..], out),
            Some(Value::Func(id)) => {
                let name = self.symbols[*id as usize].name.clone();
                self.call_named(&name, &raw[1..], out)
            }
            _ => Err(RtError::arg(3012, "DO", args).into()),
        }
    }

    /// hb_threadOnce( @xOnce, [bAction] ): evaluates the block when `xOnce` is
    /// NIL, that is only the first time, and tells whether it did.
    fn thread_once(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        if !matches!(args.first(), None | Some(Value::Nil)) {
            return Ok(Value::Logical(false));
        }
        self.set_ref_arg(0, Value::Logical(true));
        if let Some(Value::Block(block)) = args.get(1) {
            self.call_block(None, *block, &[], out)?;
        }
        Ok(Value::Logical(true))
    }

    /// hb_mutexCreate(): a program has one thread, so a mutex is always free
    /// for it and only counts its locks.
    fn mutex_create(&mut self, _: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        self.mutexes.push(0);
        Ok(Value::pointer(self.mutexes.len()))
    }

    fn mutex(&mut self, value: Option<&Value>) -> Option<&mut u32> {
        match value {
            Some(Value::Pointer(p)) => self.mutexes.get_mut(p.address().checked_sub(1)?),
            _ => None,
        }
    }

    /// hb_mutexLock( pMutex, [nTimeout] )
    fn mutex_lock(&mut self, args: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        match self.mutex(args.first()) {
            Some(count) => {
                *count += 1;
                Ok(Value::Logical(true))
            }
            None => Err(RtError::arg(3012, "HB_MUTEXLOCK", args).into()),
        }
    }

    /// hb_mutexUnlock( pMutex ): false when it is not locked.
    fn mutex_unlock(&mut self, args: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        match self.mutex(args.first()) {
            Some(count) => {
                let locked = *count > 0;
                *count = count.saturating_sub(1);
                Ok(Value::Logical(locked))
            }
            None => Err(RtError::arg(3012, "HB_MUTEXUNLOCK", args).into()),
        }
    }

    /// hb_mtvm(): whether threads are available.
    fn mt_vm(&mut self, _: &[Value], _: &mut dyn Write) -> Result<Value, Fault> {
        Ok(Value::Logical(false))
    }

    /// HB_LibDo( cFunction, [xArg, ...] ): calls a function by its name;
    /// NIL when there is none.
    fn lib_do(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        match args.first() {
            Some(Value::String(name, _)) if self.callable(&upper(name)) => {
                let raw = self.raw_args();
                self.call_named(&upper(name), &raw[1..], out)
            }
            _ => Ok(Value::Nil),
        }
    }

    /// HB_ExecFromArray( xFunction, [aParams] ), ( oObject, cMessage,
    /// [aParams] ) or ( { the same with the parameters behind } ), where
    /// xFunction is a name, `@Name()` or a block. Error 1099.
    fn exec_from_array(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let error = || -> Fault {
            RtError::arg(1099, "HB_ExecFromArray", &param_errors(args, 3)).into()
        };
        let (target, params) = match args {
            [Value::Array(all)] => {
                let items = self.heap.items(*all).to_vec();
                let split = match items.first() {
                    Some(Value::Object(_)) => 2,
                    _ => 1,
                };
                if items.len() < split {
                    return Err(error());
                }
                (items[..split].to_vec(), items[split..].to_vec())
            }
            [target @ .., Value::Array(params)] if !target.is_empty() => {
                (target.to_vec(), self.heap.items(*params).to_vec())
            }
            [target @ .., Value::Nil] if !target.is_empty() => (target.to_vec(), Vec::new()),
            _ => (args.to_vec(), Vec::new()),
        };
        match target.as_slice() {
            [object @ Value::Object(_), message] => {
                let name = match message {
                    Value::String(name, _) => upper(name),
                    Value::Func(id) => self.symbols[*id as usize].name.to_string(),
                    _ => return Err(error()),
                };
                self.send_message(object.clone(), &name, &params, out)
            }
            [Value::String(name, _)] => {
                let name = upper(name);
                if !self.callable(&name) {
                    return Err(error());
                }
                self.call_named(&name, &params, out)
            }
            [Value::Func(id)] => {
                let name = self.symbols[*id as usize].name.clone();
                self.call_named(&name, &params, out)
            }
            [Value::Block(block)] => {
                Ok(self.call_block(Some(Rc::from("EVAL")), *block, &params, out)?)
            }
            _ => Err(error()),
        }
    }

    /// hb_ForNext( nStart, nEnd | bEnd, bCode, [nStep] ): the block with
    /// the numbers from nStart to nEnd; a block of the end runs again
    /// before every round.
    fn for_next(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let Some(Value::Block(code)) = args.get(2) else {
            return Ok(Value::Nil);
        };
        let via = || Some(Rc::from("HB_FORNEXT"));
        let step = integer(args, 3).unwrap_or(i64::from(args.len() < 4));
        let mut n = integer(args, 0).unwrap_or(0);
        loop {
            let end = match args.get(1) {
                Some(Value::Block(end)) => {
                    let end = self.call_block(via(), *end, &[], out)?;
                    integer(&[end], 0)
                }
                _ => integer(args, 1),
            };
            if n > end.unwrap_or(0) {
                return Ok(Value::Nil);
            }
            self.call_block(via(), *code, &[Value::int_put(n)], out)?;
            n = n.saturating_add(step);
            if n == i64::MAX {
                return Ok(Value::Nil);
            }
        }
    }

    /// RAScan( aArray, xValue, [nStart], [nCount], [lExact] ): AScan() from
    /// the end to the beginning.
    fn rascan(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let (Some(Value::Array(array)), Some(value)) = (args.first(), args.get(1)) else {
            return Ok(Value::int_put(0));
        };
        let len = self.heap.len(*array) as i64;
        let start = integer(args, 2).filter(|&n| n >= 1).unwrap_or(len);
        if start > len {
            return Ok(Value::int_put(0));
        }
        let count = integer(args, 3).unwrap_or(start).min(start);
        let exact = matches!(args.get(4), Some(Value::Logical(true)));
        for position in (start - count.max(0) + 1..=start).rev() {
            // The block may have made the array shorter.
            let Some(item) = self.heap.items(*array).get(position as usize - 1).cloned() else {
                continue;
            };
            let block_args = [item.clone(), Value::int_put(position)];
            if self.scan_hit("RASCAN", value, &item, &block_args, exact, out)? {
                return Ok(Value::int_put(position));
            }
        }
        Ok(Value::int_put(0))
    }

    /// hb_WAEval( bBlock ): the block with every work area in use selected.
    fn wa_eval(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let Some(Value::Block(block)) = args.first() else {
            let mut error = RtError::base(gen::ARG, 1005, "HB_WAEVAL", args);
            error.subsystem = "DBCMD";
            return Err(error.into());
        };
        let selected = self.areas.current_number();
        let mut result = Ok(Value::Nil);
        for number in self.areas.numbers() {
            // The block may have closed it.
            if self.areas.get(number).is_none() {
                continue;
            }
            self.areas.set_current(number);
            result = self.call_block(Some(Rc::from("HB_WAEVAL")), *block, &[], out);
            if result.is_err() {
                break;
            }
        }
        self.areas.set_current(selected);
        result?;
        Ok(Value::Nil)
    }

    /// The arguments with the name of a field replaced by its position.
    fn with_field_number(&self, args: &[Value]) -> Vec<Value> {
        let mut args = args.to_vec();
        if let (Some(Value::String(name, _)), Some(area)) = (args.first(), self.areas.current_ref())
        {
            args[0] = Value::int_put(area.field_index(name) as i64);
        }
        args
    }

    /// hb_FieldGet( nField | cField ).
    fn hb_field_get(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let args = self.with_field_number(args);
        self.call_named("FIELDGET", &args, out)
    }

    /// hb_FieldPut( nField | cField, xValue ).
    fn hb_field_put(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let args = self.with_field_number(args);
        self.call_named("FIELDPUT", &args, out)
    }
}

fn upper(name: &[u8]) -> String {
    String::from_utf8_lossy(name).trim().to_ascii_uppercase()
}

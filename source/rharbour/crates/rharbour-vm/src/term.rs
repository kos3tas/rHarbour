//! Keyboard wait states that run codeblocks: Inkey() with its blocks,
//! SET KEY, WAIT, MENU TO and AChoice() (`source/rtl/inkey.c`,
//! `setkey.c`, `setfunc.prg`, `wait.prg`, `menuto.prg`,
//! `achoice.prg`), and the end of the program by Alt+C
//! (`hb_vmRequestCancel()` in `source/vm/hvm.c`).

use crate::db::DbFn;
use crate::{Fault, Target, Unwind, Vm};
use rharbour_runtime::gt::{key, mouse, CLR_ENHANCED, CLR_STANDARD, CLR_UNSELECTED, SC_NONE};
use rharbour_runtime::{BlockRef, Ctx, RtError, Value, EOL};
use std::io::Write;
use std::rc::Rc;

pub(crate) const FUNCTIONS: &[(&str, DbFn)] = &[
    ("INKEY", Vm::inkey),
    ("SETINKEYBEFOREBLOCK", Vm::set_inkey_before_block),
    ("SETINKEYAFTERBLOCK", Vm::set_inkey_after_block),
    ("SETKEY", Vm::set_key),
    ("HB_SETKEY", Vm::hb_set_key),
    ("HB_SETKEYARRAY", Vm::set_key_array),
    ("HB_SETKEYGET", Vm::set_key_get),
    ("HB_SETKEYCHECK", Vm::set_key_check),
    ("HB_SETKEYSAVE", Vm::set_key_save),
    ("__SETFUNCTION", Vm::set_function),
    ("__WAIT", Vm::wait),
    ("__ATPROMPT", Vm::at_prompt),
    ("__MENUTO", Vm::menu_to),
    ("ACHOICE", Vm::achoice),
    ("HB_IDLEADD", Vm::idle_add),
    ("HB_IDLEDEL", Vm::idle_del),
    ("HB_IDLESTATE", Vm::idle_state),
    ("HB_IDLESLEEP", Vm::idle_sleep),
    ("HB_IDLERESET", |_, _, _| Ok(Value::Nil)),
];

/// Native codeblock of __SetFunction(): `{|| __Keyboard( xString ) }`
/// with the text in its first capture.
pub(crate) const KEYBOARD_BLOCK: u32 = 2;

/// A key of SET KEY.
#[derive(Clone)]
struct HotKey {
    code: i32,
    action: Value,
    /// The condition of hb_SetKey(), a block or NIL.
    active: Value,
}

/// State of the wait states, kept between calls.
pub(crate) struct State {
    /// SetInkeyBeforeBlock() and SetInkeyAfterBlock().
    before: Value,
    after: Value,
    /// SET KEY in the order the keys were set.
    keys: Vec<HotKey>,
    /// @ PROMPT items of each level of MENU TO: row, column, prompt,
    /// message and color.
    levels: Vec<Vec<[Value; 5]>>,
    /// Level that @ PROMPT adds to, from 1.
    pointer: usize,
    /// hb_IdleAdd(): handles and blocks of the background tasks.
    idle: Vec<(i64, Value)>,
    idle_handle: i64,
}

impl State {
    pub(crate) fn new() -> Self {
        Self {
            before: Value::Nil,
            after: Value::Nil,
            keys: Vec::new(),
            levels: Vec::new(),
            pointer: 1,
            idle: Vec::new(),
            idle_handle: 0,
        }
    }

    /// Values to keep alive in the garbage collection.
    pub(crate) fn values(&self) -> impl Iterator<Item = &Value> {
        [&self.before, &self.after]
            .into_iter()
            .chain(self.keys.iter().flat_map(|key| [&key.action, &key.active]))
            .chain(self.levels.iter().flatten().flatten())
            .chain(self.idle.iter().map(|(_, block)| block))
    }
}

fn number(args: &[Value], index: usize) -> Option<f64> {
    args.get(index).and_then(Value::as_f64)
}

/// `hb_parni()`.
fn int(args: &[Value], index: usize) -> i32 {
    number(args, index).map_or(0, |n| n as i64 as i32)
}

fn int_value(value: &Value) -> i32 {
    value.as_f64().map_or(0, |n| n as i64 as i32)
}

fn text(value: &Value) -> Option<&[u8]> {
    match value {
        Value::String(s, _) => Some(s),
        _ => None,
    }
}

/// `Empty()` of a string.
fn is_blank(text: &[u8]) -> bool {
    text.iter().all(|c| b" \t\r\n".contains(c))
}

fn num(n: i32) -> Value {
    Value::int_push(i64::from(n))
}

impl Vm {
    // ----- helpers -------------------------------------------------------

    /// The terminal with the code page and SET CANCEL of the runtime.
    fn term_sync(&mut self) {
        self.gt.page = self.settings.codepage;
        self.gt.display = self.settings.display;
        self.gt.cancel = self.settings.term.cancel;
        self.gt.debug = self.settings.term.debug && self.debug.is_active();
    }

    /// Calls a library function by name, as a PRG function would.
    pub(crate) fn call_named(
        &mut self,
        name: &str,
        args: &[Value],
        out: &mut dyn Write,
    ) -> Result<Value, Fault> {
        let symbol = self.symbol(name);
        self.call_symbol(symbol, args, None, out)
    }

    /// Calls the function of a symbol; `via` is the native function that
    /// shows as its caller.
    pub(crate) fn call_symbol(
        &mut self,
        symbol: u32,
        args: &[Value],
        via: Option<Rc<str>>,
        out: &mut dyn Write,
    ) -> Result<Value, Fault> {
        if let Target::Builtin(builtin) = self.symbols[symbol as usize].target {
            let values: Vec<Value> = args.iter().map(|v| self.heap.deref(v)).collect();
            let mut ctx = Ctx {
                settings: &mut self.settings,
                heap: &mut self.heap,
                out: &mut *out,
                refs: args,
                files: &mut self.files,
                gt: &mut self.gt,
            };
            return builtin(&mut ctx, &values)
                .map_err(|e| Fault::Error(Box::new(e), Some(self.symbols[symbol as usize].name.clone())));
        }
        let stop = self.frames.len();
        let height = self.stack.len();
        self.stack.extend_from_slice(args);
        self.call(symbol, args.len(), out)?;
        if self.frames.len() > stop {
            if via.is_some() {
                self.frames.last_mut().expect("frame").via = via;
            }
            Ok(self.execute(out, stop)?)
        } else {
            let result = self.pop();
            self.stack.truncate(height);
            Ok(result)
        }
    }

    /// Evaluates the text of a macro (`hb_macroCompile()` and
    /// `hb_macroRun()`); `None` when it does not compile.
    fn eval_text(&mut self, text: &[u8], out: &mut dyn Write) -> Result<Option<Value>, Fault> {
        let Some((unit, _)) = self.compile_macro(text, rharbour_bytecode::MacroKind::Value) else {
            return Ok(None);
        };
        let stop = self.frames.len();
        self.enter_macro(unit, 0)?;
        Ok(Some(self.execute(out, stop)?))
    }

    /// Name and line of the PRG function that called the running native
    /// (`ProcName( 1 )` and `ProcLine( 1 )` inside the native).
    fn caller(&self) -> (Value, Value) {
        match self.level(0) {
            Some(level) => (
                Value::string(&level.procedure),
                Value::int_push(i64::from(level.line)),
            ),
            None => (Value::string(""), Value::int_push(0)),
        }
    }

    /// Ends the program after Alt+C: the call stack goes to the standard
    /// error, then the program quits.
    pub(crate) fn cancel(&mut self, native: Option<&str>, out: &mut dyn Write) -> Unwind {
        self.gt.cancel_request = false;
        let mut levels: Vec<(String, u32)> =
            native.map(|n| (n.to_string(), 0)).into_iter().collect();
        levels.extend(self.call_stack().into_iter().map(|l| (l.procedure, l.line)));
        let mut text = String::from(EOL);
        for (i, (name, line)) in levels.iter().enumerate() {
            if i == 0 {
                text.push_str(&format!("Cancelled at: {name} ({line}){EOL}"));
            } else {
                text.push_str(&format!("{name} ({line}){EOL}"));
            }
        }
        let _ = self.gt.out_err(out, text.as_bytes());
        // Alt+C ends the program, not the thread.
        self.quit_all();
        Unwind::Quit(self.error_level)
    }

    /// Fails when Alt+C asked to end the program.
    pub(crate) fn check_cancel(
        &mut self,
        native: Option<&str>,
        out: &mut dyn Write,
    ) -> Result<(), Fault> {
        if self.gt.cancel_request {
            return Err(self.cancel(native, out).into());
        }
        Ok(())
    }

    /// `Inkey()`: the before block, the key, then the after block, which
    /// may change the key; 0 from it waits for another key.
    fn read_key(
        &mut self,
        wait: bool,
        seconds: f64,
        mask: i32,
        out: &mut dyn Write,
    ) -> Result<i32, Fault> {
        let via: Rc<str> = Rc::from("INKEY");
        if let Value::Block(block) = self.term.before {
            self.call_block(Some(via.clone()), block, &[], out)?;
        }
        loop {
            self.term_sync();
            let key = if self.debug.is_active() {
                self.debug_inkey(wait, seconds, mask, out)?
            } else if wait && !self.term.idle.is_empty() {
                self.idle_inkey(seconds, mask, out)?
            } else {
                self.gt.inkey(out, wait, seconds, mask)
            };
            self.check_cancel(Some("INKEY"), out)?;
            if key == 0 && rharbour_runtime::threads::interrupted() {
                if let Some(unwind) = self.poll(out) {
                    return Err(unwind.into());
                }
            }
            let Value::Block(after) = self.term.after else {
                return Ok(key);
            };
            if key == 0 {
                return Ok(0);
            }
            let result = self.call_block(Some(via.clone()), after, &[num(key)], out)?;
            let key = int_value(&self.read(&result));
            self.gt.keys.last = key;
            if key != 0 {
                return Ok(key);
            }
        }
    }

    /// A wait for a key that runs the hb_IdleAdd() tasks while no key
    /// comes, about ten times a second.
    fn idle_inkey(&mut self, seconds: f64, mask: i32, out: &mut dyn Write) -> Result<i32, Fault> {
        const SLICE: f64 = 0.1;
        let deadline = (seconds * 100.0 >= 1.0)
            .then(|| std::time::Instant::now() + std::time::Duration::from_secs_f64(seconds));
        loop {
            let slice = match deadline {
                Some(end) => {
                    let left = end.saturating_duration_since(std::time::Instant::now());
                    if left.is_zero() {
                        return Ok(0);
                    }
                    left.as_secs_f64().clamp(0.01, SLICE)
                }
                None => SLICE,
            };
            let key = self.gt.inkey(out, true, slice, mask);
            if key != 0 || self.gt.cancel_request || self.term.idle.is_empty() {
                return Ok(key);
            }
            self.run_idle(out)?;
        }
    }

    /// One round of the background tasks (`hb_idleState()`).
    fn run_idle(&mut self, out: &mut dyn Write) -> Result<(), Fault> {
        let via: Rc<str> = Rc::from("HB_IDLESTATE");
        let blocks: Vec<BlockRef> = self
            .term
            .idle
            .iter()
            .filter_map(|(_, v)| match v {
                Value::Block(b) => Some(*b),
                _ => None,
            })
            .collect();
        for block in blocks {
            self.call_block(Some(via.clone()), block, &[], out)?;
        }
        Ok(())
    }

    /// Waits for a key (`Inkey( 0 )`).
    fn wait_key(&mut self, out: &mut dyn Write) -> Result<i32, Fault> {
        let mask = self.settings.term.event_mask as i32;
        self.read_key(true, 0.0, mask, out)
    }

    /// The block of a SET KEY (`SetKey( nKey )`).
    fn key_action(&self, key: i32) -> Option<BlockRef> {
        self.term.keys.iter().find_map(|hot| match hot.action {
            Value::Block(block) if hot.code == key => Some(block),
            _ => None,
        })
    }

    // ----- functions -----------------------------------------------------

    /// Inkey( [nSeconds], [nEventMask] ).
    fn inkey(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        if self.ole.waiting() {
            // Objects the program does not use any more end now.
            self.heap.force_collect();
            self.maybe_collect();
        }
        let wait = args.len() == 1 || (args.len() > 1 && number(args, 0).is_some());
        let seconds = number(args, 0).unwrap_or(0.0);
        let mask =
            number(args, 1).map_or(self.settings.term.event_mask as i32, |n| n as i64 as i32);
        Ok(num(self.read_key(wait, seconds, mask, out)?))
    }

    /// hb_IdleAdd( bBlock ): adds a background task run while the program
    /// waits for a key; returns its handle (NIL for a non-block).
    /// xHarbour gives a pointer, rHarbour a number.
    fn idle_add(&mut self, args: &[Value], _out: &mut dyn Write) -> Result<Value, Fault> {
        let Some(block @ Value::Block(_)) = args.first() else {
            return Ok(Value::Nil);
        };
        self.term.idle_handle += 1;
        let handle = self.term.idle_handle;
        self.term.idle.push((handle, block.clone()));
        Ok(Value::int_put(handle))
    }

    /// hb_IdleDel( nHandle ): removes a background task and returns its
    /// block.
    fn idle_del(&mut self, args: &[Value], _out: &mut dyn Write) -> Result<Value, Fault> {
        let Some(handle) = number(args, 0).map(|n| n as i64) else {
            return Ok(Value::Nil);
        };
        Ok(match self.term.idle.iter().position(|(h, _)| *h == handle) {
            Some(i) => self.term.idle.remove(i).1,
            None => Value::Nil,
        })
    }

    /// hb_IdleState(): runs the background tasks once.
    fn idle_state(&mut self, _args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        self.run_idle(out)?;
        Ok(Value::Nil)
    }

    /// hb_IdleSleep( nSeconds ): waits, running the background tasks.
    fn idle_sleep(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let seconds = number(args, 0).unwrap_or(0.0);
        if seconds > 0.0 {
            let end = std::time::Instant::now() + std::time::Duration::from_secs_f64(seconds);
            loop {
                self.run_idle(out)?;
                let left = end.saturating_duration_since(std::time::Instant::now());
                if left.is_zero()
                    || self.gt.cancel_request
                    || rharbour_runtime::threads::interrupted()
                {
                    break;
                }
                let left = left.min(std::time::Duration::from_millis(100));
                rharbour_runtime::threads::allow_with(self, || std::thread::sleep(left));
            }
        }
        Ok(Value::Nil)
    }

    /// SetInkeyBeforeBlock( [bBlock] ): the old block; any other value
    /// than a block removes it.
    fn set_inkey_before_block(
        &mut self,
        args: &[Value],
        _out: &mut dyn Write,
    ) -> Result<Value, Fault> {
        let old = self.term.before.clone();
        if let Some(new) = args.first() {
            self.term.before = if matches!(new, Value::Block(_)) {
                new.clone()
            } else {
                Value::Nil
            };
        }
        Ok(old)
    }

    /// SetInkeyAfterBlock( [bBlock] ).
    fn set_inkey_after_block(
        &mut self,
        args: &[Value],
        _out: &mut dyn Write,
    ) -> Result<Value, Fault> {
        let old = self.term.after.clone();
        if let Some(new) = args.first() {
            self.term.after = if matches!(new, Value::Block(_)) {
                new.clone()
            } else {
                Value::Nil
            };
        }
        Ok(old)
    }

    /// hb_SetKeySave( [aKeys] ): the blocks of all keys as an array of
    /// `{ nKey, bAction, bIsActive }`; an array of that form replaces them, any
    /// other value but NIL removes them.
    fn set_key_save(&mut self, args: &[Value], _out: &mut dyn Write) -> Result<Value, Fault> {
        let mut old = Vec::new();
        for key in self.term.keys.clone() {
            old.push(self.heap.array(vec![num(key.code), key.action, key.active]));
        }
        let old = self.heap.array(old);
        let Some(new) = args.first().filter(|v| !matches!(v, Value::Nil)) else {
            return Ok(old);
        };
        self.term.keys.clear();
        if let Value::Array(list) = new {
            for item in self.heap.items(*list).to_vec() {
                let Value::Array(item) = item else { continue };
                if let [code, action, rest @ ..] = &self.heap.items(item).to_vec()[..] {
                    self.put_key(int_value(code), action, rest.first());
                }
            }
        }
        Ok(old)
    }

    /// SetKey( nKey, [bAction] ): the block of a key; with a second
    /// argument sets it (a non-block removes it) and returns the old one.
    /// The third argument of xHarbour's documentation (a condition) is
    /// not built in xHarbour's library and is ignored.
    fn set_key(&mut self, args: &[Value], _out: &mut dyn Write) -> Result<Value, Fault> {
        let Some(code) = number(args, 0) else {
            return Ok(Value::Nil);
        };
        let code = code as i64 as i32;
        if args.len() == 1 {
            return Ok(self.hot_key(code).map_or(Value::Nil, |key| key.action));
        }
        Ok(self.put_key(code, &args[1], None))
    }

    fn hot_key(&self, code: i32) -> Option<HotKey> {
        self.term.keys.iter().find(|key| key.code == code).cloned()
    }

    /// Sets the block of a key, removes it when `action` is no block; the
    /// block before. A condition that is no block is left out.
    fn put_key(&mut self, code: i32, action: &Value, active: Option<&Value>) -> Value {
        if code == 0 {
            return Value::Nil;
        }
        let keys = &mut self.term.keys;
        let found = keys.iter().position(|key| key.code == code);
        let new = matches!(action, Value::Block(_)).then(|| HotKey {
            code,
            action: action.clone(),
            active: active.filter(|v| matches!(v, Value::Block(_))).cloned().unwrap_or(Value::Nil),
        });
        match (found, new) {
            (Some(i), Some(new)) => std::mem::replace(&mut keys[i], new).action,
            (Some(i), None) => keys.remove(i).action,
            (None, new) => {
                keys.extend(new);
                Value::Nil
            }
        }
    }

    /// The key as hb_SetKey() finds it: an extended code that has no block
    /// of its own is tried as the code of `inkey.ch`. None when there is no
    /// block or its condition gives .F.
    fn active_key(&mut self, code: i32, out: &mut dyn Write) -> Result<Option<HotKey>, Fault> {
        let mut key = self.hot_key(code);
        if key.is_none() {
            let standard = rharbour_runtime::gt::ext::standard(code, self.settings.codepage);
            if standard != code {
                key = self.hot_key(standard);
            }
        }
        let Some(key) = key else { return Ok(None) };
        if let Value::Block(active) = key.active {
            let result = self.call_block(Some(Rc::from("HB_SETKEY")), active, &[num(key.code)], out)?;
            if matches!(self.read(&result), Value::Logical(false)) {
                return Ok(None);
            }
        }
        Ok(Some(key))
    }

    /// hb_SetKey( nKey, [bAction], [bIsActive] ): SetKey() with a
    /// condition; read, it gives the block only while the condition is
    /// met.
    fn hb_set_key(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let code = int(args, 0);
        if args.len() == 1 && code != 0 {
            return Ok(self.active_key(code, out)?.map_or(Value::Nil, |key| key.action));
        }
        Ok(self.put_key(code, args.get(1).unwrap_or(&Value::Nil), args.get(2)))
    }

    /// hb_SetKeyArray( aKeys, bAction, [bIsActive] ): one block for more
    /// keys.
    fn set_key_array(&mut self, args: &[Value], _out: &mut dyn Write) -> Result<Value, Fault> {
        if let (Some(Value::Array(keys)), Some(action @ Value::Block(_))) = (args.first(), args.get(1)) {
            for code in self.heap.items(*keys).to_vec() {
                self.put_key(int_value(&code), action, args.get(2));
            }
        }
        Ok(Value::Nil)
    }

    /// hb_SetKeyGet( nKey, [@bIsActive] ): the block of a key and its
    /// condition.
    fn set_key_get(&mut self, args: &[Value], _out: &mut dyn Write) -> Result<Value, Fault> {
        let Some(key) = self.hot_key(int(args, 0)) else {
            return Ok(Value::Nil);
        };
        if !matches!(key.active, Value::Nil) {
            self.set_ref_arg(1, key.active);
        }
        Ok(key.action)
    }

    /// hb_SetKeyCheck( nKey, [xArg, ...] ): runs the block of a key with
    /// the arguments and the key after them; whether there was one.
    fn set_key_check(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let code = int(args, 0);
        if code == 0 {
            return Ok(Value::Logical(false));
        }
        let Some(key) = self.active_key(code, out)? else {
            return Ok(Value::Logical(false));
        };
        if let Value::Block(action) = key.action {
            let mut call = args[1..].to_vec();
            call.push(num(key.code));
            self.call_block(Some(Rc::from("HB_SETKEYCHECK")), action, &call, out)?;
        }
        Ok(Value::Logical(true))
    }

    /// __SetFunction( nFunctionKey, [cText] ) (SET FUNCTION): the key
    /// types the text.
    fn set_function(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let key = match int(args, 0) {
            1 => key::F[0],
            11 => key::F[10],
            12 => key::F[11],
            n => 1 - n,
        };
        let text = args.get(1).cloned().unwrap_or(Value::Nil);
        let action = if matches!(text, Value::String(..) | Value::Array(_)) || text.is_numeric() {
            let cell = self.heap.new_cell(text);
            Value::Block(self.heap.new_block(rharbour_runtime::Block {
                code: rharbour_runtime::BlockCode::Native(KEYBOARD_BLOCK),
                captures: vec![cell],
                owner: None,
                class: None,
                self_class: 0,
                maker: None,
            }))
        } else {
            Value::Nil
        };
        self.set_key(&[num(key), action], out)?;
        Ok(Value::Nil)
    }

    /// __Wait( [xPrompt] ) (WAIT): one key; its character, Chr( 0 ) for
    /// keys outside 32–255.
    fn wait(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let prompt = match args.first() {
            None | Some(Value::Nil) => Value::string("Press any key to continue..."),
            Some(v) => v.clone(),
        };
        self.call_named("QOUT", &[prompt], out)?;
        let (proc_name, proc_line) = self.caller();
        let key = loop {
            let key = self.wait_key(out)?;
            match self.key_action(key) {
                Some(action) => {
                    let call = [proc_name.clone(), proc_line.clone(), Value::string("")];
                    self.call_block(Some(Rc::from("__WAIT")), action, &call, out)?;
                }
                None if (32..=255).contains(&key) => {
                    self.call_named("QQOUT", &[Value::string([key as u8])], out)?;
                    break key;
                }
                None => break 0,
            }
        };
        Ok(Value::string([key as u8]))
    }

    /// __AtPrompt( nRow, nCol, cPrompt, [xMessage], [cColor] )
    /// (@ … PROMPT): an item of the next MENU TO, shown at once.
    fn at_prompt(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let item: [Value; 5] = std::array::from_fn(|i| args.get(i).cloned().unwrap_or(Value::Nil));
        let pointer = self.term.pointer.max(1);
        self.term.pointer = pointer;
        while self.term.levels.len() < pointer {
            self.term.levels.push(Vec::new());
        }
        self.term.levels[pointer - 1].push(item.clone());
        let [row, col, prompt, _, color] = item;
        self.call_named("DISPOUTAT", &[row, col, prompt, color], out)?;
        Ok(Value::Logical(false))
    }

    /// __MenuTo( bVariable, cVariable ) (MENU TO): lets the user choose
    /// one of the @ PROMPT items; the item from 1, 0 for Esc.
    fn menu_to(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let via: Rc<str> = Rc::from("__MENUTO");
        let Some(Value::Block(variable)) = args.first().cloned() else {
            return Err(
                RtError::base(rharbour_runtime::error::gen::NOMETHOD, 1004, "EVAL", &[]).into(),
            );
        };
        let name = args
            .get(1)
            .and_then(text)
            .unwrap_or(b"")
            .to_ascii_uppercase();
        let name = String::from_utf8_lossy(&name).into_owned();
        // An undeclared variable is a PUBLIC one while the menu runs.
        let symbol = self.symbol(&name);
        let declared = self.symbols[symbol as usize].memvar.is_empty();
        if declared {
            self.declare_memvar(symbol, true);
        }
        let get = |vm: &mut Vm, out: &mut dyn Write| -> Result<Value, Fault> {
            let value = vm.call_block(Some(via.clone()), variable, &[], out)?;
            Ok(vm.read(&value))
        };
        let current = get(self, out)?;
        let mut n = current.as_f64().map_or(1, |v| v as i64);
        if self.term.pointer < 1 || self.term.pointer > self.term.levels.len() {
            n = 0;
        } else {
            self.term.pointer += 1;
            let pointer = self.term.pointer;
            let level = pointer - 2;
            let count = self.term.levels[level].len() as i64;
            if !current.is_numeric() || n < 1 {
                n = 1;
            }
            n = n.min(count);
            let intensity = self.settings.term.intensity;
            let saved_cursor = self.call_named(
                "SETCURSOR",
                &[if intensity { num(SC_NONE) } else { Value::Nil }],
                out,
            )?;
            // ReadVar() of the library (getsys.prg) holds the name.
            let saved_read_var =
                self.call_named("READVAR", &[Value::string(name.to_uppercase())], out)?;
            let mut shown_message: Vec<u8> = Vec::new();
            let mut message_col = 0i64;
            let message_row = self.settings.term.message;
            let message_center = self.settings.term.mcenter;
            let mut exit = false;
            let mut front: Value = Value::Nil;
            let mut back: Value = Value::Nil;
            while n != 0 {
                let item = self.term.levels[level][(n - 1) as usize].clone();
                if message_row > 0 {
                    if !is_blank(&shown_message) {
                        let blank = Value::string(vec![b' '; shown_message.len()]);
                        self.call_named(
                            "DISPOUTAT",
                            &[num(message_row as i32), num(message_col as i32), blank],
                            out,
                        )?;
                    }
                    let mut message = item[3].clone();
                    if let Value::Block(block) = message {
                        let value = self.call_block(Some(via.clone()), block, &[], out)?;
                        message = self.read(&value);
                    }
                    shown_message = text(&message).map(<[u8]>::to_vec).unwrap_or_default();
                    if message_center {
                        message_col =
                            (i64::from(self.gt.max_col()) - shown_message.len() as i64) / 2;
                    }
                    let shown = Value::string(&shown_message);
                    self.call_named(
                        "DISPOUTAT",
                        &[num(message_row as i32), num(message_col as i32), shown],
                        out,
                    )?;
                }
                let q = n;
                if let Some(colors) = text(&item[4]) {
                    let parts: Vec<&[u8]> = colors.split(|&c| c == b',').collect();
                    front = if is_blank(parts[0]) {
                        Value::Nil
                    } else {
                        Value::string(parts[0])
                    };
                    back = parts.get(1).map_or(Value::Nil, Value::string);
                }
                if intensity && matches!(back, Value::Nil) {
                    self.call_named("COLORSELECT", &[num(CLR_ENHANCED as i32)], out)?;
                }
                self.call_named(
                    "DISPOUTAT",
                    &[
                        item[0].clone(),
                        item[1].clone(),
                        item[2].clone(),
                        back.clone(),
                    ],
                    out,
                )?;
                if intensity && matches!(front, Value::Nil) {
                    self.call_named("COLORSELECT", &[num(CLR_STANDARD as i32)], out)?;
                }
                if exit {
                    break;
                }
                let mut key = 0;
                while key == 0 {
                    key = self.wait_key(out)?;
                    if let Some(action) = self.key_action(key) {
                        let (proc_name, proc_line) = self.caller();
                        self.call_block(Some(via.clone()), variable, &[num(n as i32)], out)?;
                        let call = [proc_name, proc_line, Value::string(&name)];
                        self.call_block(Some(via.clone()), action, &call, out)?;
                        let value = get(self, out)?;
                        n = value
                            .as_f64()
                            .map_or(0, |v| v as i64)
                            .clamp(1, count.max(1));
                        key = 0;
                    }
                }
                let wrap = self.settings.term.wrap;
                match key {
                    key::DOWN | key::RIGHT => {
                        n += 1;
                        if n > count {
                            n = if wrap { 1 } else { count };
                        }
                    }
                    key::UP | key::LEFT => {
                        n -= 1;
                        if n < 1 {
                            n = if wrap { count } else { 1 };
                        }
                    }
                    key::HOME => n = 1,
                    key::END => n = count,
                    key::ENTER | key::PGUP | key::PGDN => exit = true,
                    key::ESC => n = 0,
                    // The mouse (menuto.prg): a move over a prompt selects
                    // it, a click selects the prompt under the mouse and
                    // ends the menu even outside the prompts.
                    key::K_MOUSEMOVE | mouse::K_LBUTTONDOWN | mouse::K_LDBLCLK => {
                        let (row, col) = self.gt.mouse_pos();
                        let items = &self.term.levels[level];
                        let hit = items.iter().position(|item| {
                            let len = text(&item[2]).map_or(0, <[u8]>::len) as i32;
                            let (top, left) = (int_value(&item[0]), int_value(&item[1]));
                            row == top && col >= left && col < left + len
                        });
                        if let Some(i) = hit {
                            n = i as i64 + 1;
                        }
                        if key != key::K_MOUSEMOVE {
                            exit = true;
                        }
                    }
                    _ => {
                        // A hot key: the first letter of an item.
                        let typed = self.gt.page.to_upper(key as u8);
                        let items = &self.term.levels[level];
                        let hit = items.iter().position(|item| {
                            let prompt = text(&item[2]).unwrap_or(b"");
                            let first = prompt.iter().find(|c| !b" \t\r\n".contains(c));
                            first.is_some_and(|&c| self.gt.page.to_upper(c) == typed)
                        });
                        if let Some(i) = hit {
                            n = i as i64 + 1;
                            exit = true;
                        }
                    }
                }
                if n != 0 {
                    let item = &self.term.levels[level][(q - 1) as usize];
                    let call = [
                        item[0].clone(),
                        item[1].clone(),
                        item[2].clone(),
                        front.clone(),
                    ];
                    self.call_named("DISPOUTAT", &call, out)?;
                }
            }
            self.call_named("READVAR", &[saved_read_var], out)?;
            self.call_named("SETCURSOR", &[saved_cursor], out)?;
            self.term.pointer = pointer - 1;
            self.term
                .levels
                .truncate(self.term.pointer.saturating_sub(1));
        }
        self.call_block(Some(via.clone()), variable, &[Value::int_push(n)], out)?;
        if declared {
            self.symbols[symbol as usize].memvar.pop();
        }
        let row = self.gt.max_row() - 1;
        self.gt.set_pos(out, row, 0);
        Ok(Value::int_push(n))
    }

    /// Codeblocks of this module.
    pub(crate) fn term_block(
        &mut self,
        captures: &[rharbour_runtime::CellRef],
        out: &mut dyn Write,
    ) -> Result<Value, Fault> {
        let text = captures
            .first()
            .map_or(Value::Nil, |c| self.heap.cell(*c).clone());
        self.call_named("__KEYBOARD", &[text], out)
    }
}

// ----- AChoice() ------------------------------------------------------------

/// Modes of the user function (`achoice.ch`).
const AC_IDLE: i64 = 0;
const AC_HITTOP: i64 = 1;
const AC_HITBOTTOM: i64 = 2;
const AC_EXCEPT: i64 = 3;
const AC_NOITEM: i64 = 4;
/// Answers of the user function.
const AC_ABORT: i64 = 0;
const AC_SELECT: i64 = 1;
const AC_CONT: i64 = 2;
const AC_GOTO: i64 = 3;
const AC_REDRAW: i64 = 4;
/// Do not call the user function for this key.
const AC_NO_USER_FUNCTION: i64 = -1;

/// A running AChoice() (`TAChoice` of xHarbour).
struct Choice {
    top: i32,
    left: i32,
    bottom: i32,
    right: i32,
    items: Value,
    select: Value,
    count: i64,
    option: i64,
    first_row: i64,
    /// Its name or a block (as in Harbour).
    user_func: Option<Value>,
    array_size: usize,
    /// Rows of the window less one.
    size: i64,
    proc_name: Value,
    proc_line: Value,
}

fn arg_error(operation: &str, description: &str) -> Fault {
    RtError::base(0, 1127, operation, &[])
        .with_description(description)
        .into()
}

impl Vm {
    /// AChoice( nTop, nLeft, nBottom, nRight, acItems, [alSelect|lSelect],
    /// [cUserFunction], [nInitialItem], [nWindowRow] ): a list to choose
    /// from; the chosen item, 0 for Esc.
    fn achoice(&mut self, args: &[Value], out: &mut dyn Write) -> Result<Value, Fault> {
        let arg = |i: usize| args.get(i).cloned().unwrap_or(Value::Nil);
        let corners: Vec<Value> = (0..4)
            .map(|i| match arg(i) {
                Value::Nil => Value::int_push(0),
                v => v,
            })
            .collect();
        if corners.iter().any(|v| !v.is_numeric()) {
            return Err(arg_error(
                "ACHOICE <nTop,nLeft,nBottom,nRight>",
                "Argument type error",
            ));
        }
        let [top, left, bottom, right] = std::array::from_fn(|i| int_value(&corners[i]));
        if top > bottom {
            return Err(arg_error(
                "ACHOICE",
                "Argument error: <nTop> greater than <nBottom>",
            ));
        }
        if left > right {
            return Err(arg_error(
                "ACHOICE",
                "Argument error: <nLeft> greater than <nRight>",
            ));
        }
        let Value::Array(items) = arg(4) else {
            return Ok(Value::int_push(0));
        };
        if self.heap.len(items) == 0 {
            return Ok(Value::int_push(0));
        }
        let select = arg(5);
        match &select {
            Value::Nil | Value::Logical(_) => {}
            Value::Array(array) => {
                let valid = self
                    .heap
                    .items(*array)
                    .iter()
                    .all(|v| matches!(v, Value::Logical(_) | Value::String(..)));
                if !valid {
                    return Err(arg_error(
                        "ACHOICE",
                        "Argument error: <alSelectableItems | lSelectableItems> should contain logical or string values",
                    ));
                }
            }
            other => {
                let description = format!("Argument type error: <{}>", other.type_letter());
                return Err(arg_error(
                    "ACHOICE <alSelectableItems | lSelectableItems>",
                    &description,
                ));
            }
        }
        let user_func = match arg(6) {
            Value::Nil => None,
            Value::String(s, _) if s.is_empty() => None,
            v @ (Value::String(..) | Value::Block(_)) => Some(v),
            other => {
                let description = format!("Argument type error: <{}>", other.type_letter());
                return Err(arg_error("ACHOICE <cUserFunc>", &description));
            }
        };
        for (index, what) in [(7, "<nInitialItem>"), (8, "<nWindowRow>")] {
            let v = arg(index);
            if !matches!(v, Value::Nil) && !v.is_numeric() {
                let description = format!("Argument type error: <{}>", v.type_letter());
                return Err(arg_error(&format!("ACHOICE {what}"), &description));
            }
        }
        let (proc_name, proc_line) = self.caller();
        // Items given as arrays show their first element.
        let items = match self.heap.items(items).first() {
            Some(Value::Array(_)) => {
                let shown: Vec<Value> = self
                    .heap
                    .items(items)
                    .to_vec()
                    .iter()
                    .map(|item| {
                        let first = match item {
                            Value::Array(a) => {
                                self.heap.items(*a).first().cloned().unwrap_or(Value::Nil)
                            }
                            _ => Value::Nil,
                        };
                        match first {
                            s @ Value::String(..) => s,
                            v => Value::string(v.to_display_bytes(&self.settings)),
                        }
                    })
                    .collect();
                let array = self.heap.array(shown);
                // Rooted on the stack while the list runs.
                self.stack.push(array.clone());
                array
            }
            _ => Value::Array(items),
        };
        let max_row = self.gt.max_row();
        let max_col = self.gt.max_col();
        let top = top.clamp(0, max_row.max(0));
        let left = left.clamp(0, max_col.max(0));
        let bottom = bottom.min(max_row).max(top);
        let right = right.min(max_col).max(left);
        let mut choice = Choice {
            top,
            left,
            bottom,
            right,
            items,
            select,
            count: 0,
            option: 1,
            first_row: 0,
            user_func,
            array_size: 0,
            size: i64::from(bottom - top),
            proc_name,
            proc_line,
        };
        self.term_sync();
        choice.count = self.choice_count(&choice);
        let option = number(args, 7).map_or(1, |n| n as i64);
        choice.option = option.max(1).min(choice.count);
        let window_row = number(args, 8).map_or(0, |n| n as i64);
        let window_row = window_row.min(i64::from(bottom - top)).max(0);
        choice.first_row = (choice.option - window_row).max(1);
        if choice.count == 0 {
            return Ok(Value::int_push(0));
        }
        self.choice_validate(&mut choice, out)?;
        self.choice_draw(&choice, 0, choice.size, false, out)?;
        let result = self.choice_loop(&mut choice, out)?;
        Ok(Value::int_push(result))
    }

    /// Number of items: the strings up to the first one that is not a
    /// non-empty string.
    fn choice_count(&self, choice: &Choice) -> i64 {
        let Value::Array(items) = choice.items else {
            return 0;
        };
        self.heap
            .items(items)
            .iter()
            .take_while(|v| matches!(v, Value::String(s, _) if !s.is_empty()))
            .count() as i64
    }

    fn choice_item(&self, choice: &Choice, index: i64) -> Vec<u8> {
        let Value::Array(items) = choice.items else {
            return Vec::new();
        };
        match self.heap.items(items).get((index - 1) as usize) {
            Some(Value::String(s, _)) => s.to_vec(),
            _ => Vec::new(),
        }
    }

    /// `IsItemSelectable()`: a logical, a macro text or a block decides.
    fn choice_selectable(
        &mut self,
        choice: &Choice,
        index: i64,
        out: &mut dyn Write,
    ) -> Result<bool, Fault> {
        if index > choice.count {
            return Ok(false);
        }
        let mut select = choice.select.clone();
        if let Value::Array(array) = select {
            if index >= 1 && (index as usize) <= self.heap.len(array) {
                select = self.heap.items(array)[(index - 1) as usize].clone();
            }
        }
        Ok(match select {
            Value::Logical(l) => l,
            Value::String(text, _) => match self.eval_text(&text, out)? {
                Some(Value::Logical(l)) => l,
                _ => true,
            },
            Value::Block(block) => {
                let item = match choice.items {
                    Value::Array(items) => {
                        self.heap.items(items).get((index - 1) as usize).cloned()
                    }
                    _ => None,
                }
                .unwrap_or(Value::Nil);
                let result = self.call_block(
                    Some(Rc::from("ACHOICE")),
                    block,
                    &[item, Value::int_push(index)],
                    out,
                )?;
                !matches!(self.read(&result), Value::Logical(false))
            }
            _ => true,
        })
    }

    /// `DrawRows()`: rows `from` to `to` of the window; `hilite` shows the
    /// current item in the enhanced color.
    fn choice_draw(
        &mut self,
        choice: &Choice,
        mut from: i64,
        to: i64,
        hilite: bool,
        out: &mut dyn Write,
    ) -> Result<(), Fault> {
        self.gt.disp_begin();
        while from <= to {
            let current = choice.first_row + from;
            if current > choice.count {
                break;
            }
            let color = if current == choice.option && hilite {
                CLR_ENHANCED
            } else if self.choice_selectable(choice, current, out)? {
                CLR_STANDARD
            } else {
                CLR_UNSELECTED
            };
            self.gt.color_select(color as i32);
            let width = (choice.right - choice.left + 1) as usize;
            let mut text = self.choice_item(choice, current);
            text.resize(width, b' ');
            let row = choice.top + from as i32;
            let _ = self.gt.write_at(out, row, choice.left, &text);
            from += 1;
        }
        self.gt.disp_end(out);
        self.choice_finish_draw(choice, out);
        Ok(())
    }

    /// The end of every `DrawRows()`: the standard color and the cursor
    /// on the current item.
    fn choice_finish_draw(&mut self, choice: &Choice, out: &mut dyn Write) {
        self.gt.color_select(CLR_STANDARD as i32);
        let row = choice.top + (choice.option - choice.first_row) as i32;
        self.gt.set_pos(out, row, choice.left);
    }

    /// `ValidateArray()`: after the array changed or the current item is
    /// not selectable, counts the items again and finds a selectable one;
    /// false when there is none.
    fn choice_validate(&mut self, choice: &mut Choice, out: &mut dyn Write) -> Result<bool, Fault> {
        let size = match choice.items {
            Value::Array(items) => self.heap.len(items),
            _ => 0,
        };
        if choice.array_size != size || !self.choice_selectable(choice, choice.option, out)? {
            choice.count = self.choice_count(choice);
            choice.array_size = size;
            // xHarbour asks every item once here.
            for index in 1..=choice.count {
                self.choice_selectable(choice, index, out)?;
            }
            return self.choice_move(choice, 0, 1, 0, out);
        }
        Ok(true)
    }

    /// `MoveCursor()`: moves `step` items, skipping unselectable ones in
    /// `direction`, and scrolls the window by `scroll` rows; false when no
    /// item is selectable.
    fn choice_move(
        &mut self,
        choice: &mut Choice,
        mut step: i64,
        mut direction: i64,
        scroll: i64,
        out: &mut dyn Write,
    ) -> Result<bool, Fault> {
        if choice.count == 0 {
            return Ok(false);
        }
        self.choice_finish_draw(choice, out);
        let last_first = choice.first_row;
        choice.first_row = (choice.first_row + scroll)
            .min(choice.count - choice.size)
            .max(1);
        let mut bounces = 0;
        while bounces < 2 {
            choice.option += step;
            if choice.option < 1 {
                choice.option = 1;
                direction = 1;
                step = 0;
                bounces += 1;
                choice.first_row = 1;
            } else if choice.option > choice.count {
                choice.option = choice.count;
                direction = -1;
                step = 0;
                bounces += 1;
                choice.first_row = choice.count - choice.size;
            } else {
                step = direction;
                if self.choice_selectable(choice, choice.option, out)? {
                    break;
                }
            }
        }
        choice.first_row = choice
            .first_row
            .min(choice.option)
            .max(choice.option - choice.size)
            .min(choice.count - choice.size)
            .max(1);
        let bottom =
            (i64::from(choice.top) + choice.count - 1).min(i64::from(choice.bottom)) as i32;
        if bounces != 2 {
            if choice.first_row != last_first {
                let moved = choice.first_row - last_first;
                if moved.abs() > choice.size {
                    self.choice_draw(choice, 0, choice.size, false, out)?;
                } else {
                    self.gt.scroll(
                        out,
                        choice.top,
                        choice.left,
                        bottom,
                        choice.right,
                        moved as i32,
                        0,
                        None,
                        None,
                    );
                    if moved < 0 {
                        self.choice_draw(choice, 0, -moved - 1, false, out)?;
                    } else {
                        self.choice_draw(choice, choice.size - moved + 1, choice.size, false, out)?;
                    }
                }
            }
            self.choice_finish_draw(choice, out);
        }
        Ok(bounces != 2)
    }

    /// The item on the current row, highlighted or not.
    fn choice_current(
        &mut self,
        choice: &Choice,
        hilite: bool,
        out: &mut dyn Write,
    ) -> Result<(), Fault> {
        let row = choice.option - choice.first_row;
        self.choice_draw(choice, row, row, hilite, out)
    }

    /// `Loop()`: keys until an item is chosen or the list is left.
    fn choice_loop(&mut self, choice: &mut Choice, out: &mut dyn Write) -> Result<i64, Fault> {
        let saved_cursor = self.gt.cursor_style();
        self.gt.set_cursor_style(out, SC_NONE);
        let page = choice.size + 1;
        let no_items = !self.choice_validate(choice, out)?;
        let mut result = 0;
        let mut user_mode = AC_NOITEM;
        let mut mode = AC_CONT;
        let has_udf = choice.user_func.is_some();
        while mode > AC_ABORT {
            if mode == AC_REDRAW {
                self.choice_draw(choice, 0, choice.size, false, out)?;
            }
            if mode == AC_SELECT {
                self.term_sync();
                let mask = self.settings.term.event_mask as i32;
                let typeahead = self.settings.term.typeahead;
                if self.gt.inkey_next(out, mask, typeahead) == 0 || user_mode == AC_NO_USER_FUNCTION
                {
                    break;
                }
                self.choice_current(choice, false, out)?;
            }
            let mut key = 0;
            self.term_sync();
            let mask = self.settings.term.event_mask as i32;
            let typeahead = self.settings.term.typeahead;
            if no_items {
                user_mode = AC_NOITEM;
                mode = AC_ABORT;
            } else if self.gt.inkey_next(out, mask, typeahead) != 0 {
                key = self.read_key(false, 0.0, mask, out)?;
                user_mode = AC_EXCEPT;
                mode = AC_GOTO;
            } else if user_mode == AC_IDLE {
                self.choice_current(choice, true, out)?;
                key = self.wait_key(out)?;
                self.choice_current(choice, false, out)?;
                user_mode = AC_EXCEPT;
                mode = AC_GOTO;
            } else {
                // The user function hears AC_IDLE first.
                // Without a key: wait for one on the next round.
                user_mode = AC_IDLE;
                mode = AC_CONT;
                continue;
            }
            if let Some(action) = self.key_action(key) {
                let call = [
                    choice.proc_name.clone(),
                    choice.proc_line.clone(),
                    Value::string(""),
                ];
                self.call_block(Some(Rc::from("ACHOICE")), action, &call, out)?;
                user_mode = AC_NO_USER_FUNCTION;
                mode = AC_GOTO;
                key = 0;
                if !self.choice_validate(choice, out)? {
                    user_mode = AC_NOITEM;
                    mode = AC_ABORT;
                }
            }
            match key {
                key::UP => {
                    let before = choice.option;
                    self.choice_move(choice, -1, -1, 0, out)?;
                    user_mode = if before > choice.option {
                        AC_IDLE
                    } else {
                        AC_HITTOP
                    };
                }
                key::DOWN => {
                    let before = choice.option;
                    self.choice_move(choice, 1, 1, 0, out)?;
                    user_mode = if before < choice.option {
                        AC_IDLE
                    } else {
                        AC_HITBOTTOM
                    };
                }
                key::CTRL_HOME => {
                    let step = -(choice.option - choice.first_row);
                    self.choice_move(choice, step, 1, 0, out)?;
                    user_mode = AC_IDLE;
                }
                key::CTRL_END => {
                    let step = choice.size - (choice.option - choice.first_row);
                    self.choice_move(choice, step, -1, 0, out)?;
                    user_mode = AC_IDLE;
                }
                // The mouse wheel pages like PgUp and PgDn (achoice.prg).
                key::PGUP | mouse::K_MWFORWARD => {
                    let before = choice.option;
                    let mut go = page;
                    if choice.first_row - page < 1 {
                        go = page - (choice.first_row - page).abs() - 1;
                        if go <= 0 {
                            go = page;
                        }
                    }
                    let go = go.max(1);
                    self.choice_move(choice, -go, -1, -go, out)?;
                    user_mode = if before > choice.option {
                        AC_IDLE
                    } else {
                        AC_HITTOP
                    };
                }
                key::PGDN | mouse::K_MWBACKWARD => {
                    let before = choice.option;
                    let mut go = page;
                    if choice.first_row + page + page > choice.count {
                        go = page - ((choice.first_row + page + page) - choice.count) + 1;
                        if go <= 0 {
                            go = page;
                        }
                    }
                    let go = go.max(1);
                    self.choice_move(choice, go, 1, go, out)?;
                    user_mode = if before < choice.option {
                        AC_IDLE
                    } else {
                        AC_HITBOTTOM
                    };
                }
                key::HOME => {
                    if has_udf {
                        user_mode = AC_EXCEPT;
                    } else {
                        let (step, scroll) = (-(choice.option - 1), choice.first_row - 1);
                        self.choice_move(choice, step, -1, scroll, out)?;
                        user_mode = AC_NO_USER_FUNCTION;
                    }
                }
                key::CTRL_PGUP => {
                    let (step, scroll) = (-(choice.option - 1), choice.first_row - 1);
                    self.choice_move(choice, step, -1, scroll, out)?;
                    user_mode = AC_IDLE;
                }
                key::END => {
                    if has_udf {
                        user_mode = AC_EXCEPT;
                    } else {
                        let step = choice.count - choice.option;
                        self.choice_move(choice, step, 1, step, out)?;
                        user_mode = AC_NO_USER_FUNCTION;
                    }
                }
                key::CTRL_PGDN => {
                    let step = choice.count - choice.option;
                    let scroll = (choice.count - choice.size - choice.first_row).max(0);
                    self.choice_move(choice, step, 1, scroll, out)?;
                    user_mode = AC_IDLE;
                }
                key::ENTER => {
                    if has_udf {
                        user_mode = AC_EXCEPT;
                    } else {
                        user_mode = AC_NO_USER_FUNCTION;
                        mode = AC_SELECT;
                    }
                }
                key::LEFT | key::RIGHT | key::ESC => {
                    if has_udf {
                        user_mode = AC_EXCEPT;
                    } else {
                        user_mode = AC_NO_USER_FUNCTION;
                        mode = AC_ABORT;
                    }
                }
                key::CTRL_LEFT | key::CTRL_RIGHT | key::CTRL_UP | key::CTRL_DOWN => {
                    user_mode = AC_EXCEPT;
                }
                // A click moves to the item under the mouse, a double click
                // chooses it; with a user function the double click acts
                // as Enter in LastKey() (achoice.prg `HitTest()`).
                mouse::K_LBUTTONDOWN | mouse::K_LDBLCLK => {
                    let (row, col) = self.gt.mouse_pos();
                    if (choice.left..=choice.right).contains(&col)
                        && (choice.top..=choice.bottom).contains(&row)
                    {
                        let index = choice.first_row + i64::from(row - choice.top);
                        if self.choice_selectable(choice, index, out)? {
                            self.choice_move(choice, index - choice.option, 1, 0, out)?;
                            if key != mouse::K_LDBLCLK {
                                user_mode = AC_NO_USER_FUNCTION;
                            } else if has_udf {
                                self.gt.keys.last = key::ENTER;
                            } else {
                                user_mode = AC_NO_USER_FUNCTION;
                                mode = AC_SELECT;
                            }
                        }
                    }
                }
                _ => {}
            }
            if has_udf && user_mode != AC_NO_USER_FUNCTION {
                mode = self.choice_udf(choice, user_mode, out)?;
                if !self.choice_validate(choice, out)? {
                    mode = AC_ABORT;
                }
            }
            if mode == AC_SELECT {
                result = choice.option;
            } else if mode == AC_GOTO && (32..=255).contains(&key) {
                // The next item that starts with the typed letter.
                let typed = self.gt.page.to_upper(key as u8);
                let mut index = choice.option;
                loop {
                    index += 1;
                    if index > choice.count {
                        index = 1;
                    }
                    if index == choice.option {
                        break;
                    }
                    let first = self.choice_item(choice, index).first().copied();
                    if first.is_some_and(|c| self.gt.page.to_upper(c) == typed)
                        && self.choice_selectable(choice, index, out)?
                    {
                        let step = index - choice.option;
                        self.choice_move(choice, step, 1, 0, out)?;
                        break;
                    }
                }
            }
        }
        self.choice_current(choice, false, out)?;
        self.gt.set_cursor_style(out, saved_cursor);
        Ok(result)
    }

    /// Calls the user function with the mode, the item and the row in the
    /// window; returns what to do next.
    fn choice_udf(
        &mut self,
        choice: &mut Choice,
        user_mode: i64,
        out: &mut dyn Write,
    ) -> Result<i64, Fault> {
        let call = [
            Value::int_push(user_mode),
            Value::int_push(choice.option),
            Value::int_push(choice.option - choice.first_row),
        ];
        let answer = match choice.user_func.clone().unwrap_or(Value::Nil) {
            Value::Block(block) => {
                self.call_block(Some(Rc::from("ACHOICE")), block, &call, out)?
            }
            Value::String(name, _) => {
                let name = String::from_utf8_lossy(&name).trim().to_ascii_uppercase();
                self.call_named(&name, &call, out)?
            }
            _ => Value::Nil,
        };
        let answer = self.read(&answer);
        // NIL aborts as in Clipper.
        let mut mode = match answer {
            Value::Nil => AC_ABORT,
            v => v.as_f64().map_or(AC_CONT, |n| n as i64),
        };
        if !(0..=AC_REDRAW).contains(&mode) {
            mode = AC_CONT;
        }
        let size = match choice.items {
            Value::Array(items) => self.heap.len(items),
            _ => 0,
        };
        if mode != AC_ABORT && choice.array_size != size {
            choice.count = self.choice_count(choice);
            if choice.count > 0 {
                self.choice_draw(choice, 0, choice.size, false, out)?;
            }
        }
        Ok(mode)
    }
}

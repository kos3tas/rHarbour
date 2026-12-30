//! The short way through common instructions.
//!
//! Before a function runs for the first time its code is prepared: every
//! instruction gets a [`Step`] at the same place. A step names what the
//! instruction works with (the number of a memvar's symbol, a constant as a
//! value), and the loads before an operator join it: `n + i` is one step
//! that takes both operands where they are, without the stack. A jump into
//! the middle of such a group finds the steps of the single instructions.
//!
//! [`Vm::run_fast`] runs loads and stores of variables, arithmetic and
//! comparisons of numbers and strings, jumps and calls of PRG functions
//! without leaving its loop. Everything that may launch an error, run other
//! code or change the state of the VM in another way stays with
//! [`Vm::step`]: at such an instruction, or at operands of other types, the
//! loop ends *before* the step with nothing changed. The results are those
//! of `step()`, which stays the complete description of every instruction.

use crate::{Target, Unwind, Vm};
use rharbour_bytecode::Op;
use rharbour_runtime::{ops, Heap, Value};
use std::cmp::Ordering;
use std::rc::Rc;

/// Where an operand is.
#[derive(Clone, Copy, Debug)]
enum Arg {
    /// On the stack: the right operand on its top, the left one below it
    /// (or on the top when only the right one comes from elsewhere).
    Stack,
    Local(u16),
    Static(u32),
    /// The memvar of a symbol.
    Memvar(u32),
    /// The same for a name that may be a field of the current work area.
    Var(u32),
    Const(u32),
}

#[derive(Clone, Copy, Debug)]
enum Arithmetic {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
}

#[derive(Clone, Copy, Debug)]
enum Test {
    Equal,
    ExactEqual,
    NotEqual,
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
    InString,
    /// The test of a FOR loop with a constant step up or down.
    ForUp,
    ForDown,
}

/// A prepared instruction. `len` is the number of instructions it stands
/// for.
#[derive(Clone, Copy, Debug)]
enum Step {
    /// Left to `step()`.
    Other,
    Push(Arg),
    /// A string constant for a variable: a string of its own, because a
    /// function of a library may write into it (`dll.rs`).
    PushText(u32),
    StoreLocal(u16),
    StoreStatic(u32),
    StoreMemvar(u32),
    Dup,
    Pop,
    Arithmetic { op: Arithmetic, a: Arg, b: Arg, len: u8 },
    Test { op: Test, a: Arg, b: Arg, len: u8 },
    /// The test of a FOR loop with its step on the stack.
    ForTest,
    Index { a: Arg, b: Arg, len: u8 },
    IndexStore { a: Arg, b: Arg, len: u8 },
    IncDec(bool),
    Not,
    Jump(u32),
    JumpFalse(u32),
    Line(u32),
    Call { symbol: u32, argc: u16 },
    Return,
}

/// The prepared code of a function.
pub(crate) struct Prepared {
    steps: Box<[Step]>,
    constants: Box<[Value]>,
}

/// The order of two operands of `<` and its siblings, `None` for types that
/// are left to `step()`.
fn order(vm: &Vm, a: &Value, b: &Value) -> Option<Ordering> {
    match (a, b) {
        (Value::Int { value: x, .. }, Value::Int { value: y, .. }) => Some(x.cmp(y)),
        (Value::String(x, _), Value::String(y, _)) => Some(ops::str_cmp(x, y, false, &vm.settings)),
        _ => a.as_f64()?.partial_cmp(&b.as_f64()?),
    }
}

/// `=` and `==`, `None` for types that are left to `step()`.
fn equal(vm: &Vm, a: &Value, b: &Value, exact: bool) -> Option<bool> {
    Some(match (a, b) {
        (Value::Nil, Value::Nil) => true,
        (Value::Object(_), _) | (_, Value::Object(_)) => return None,
        (Value::Nil, _) | (_, Value::Nil) => false,
        (Value::Int { value: x, .. }, Value::Int { value: y, .. }) => x == y,
        (Value::Logical(x), Value::Logical(y)) => x == y,
        (Value::Date(x), Value::Date(y)) => x == y,
        (Value::String(x, _), Value::String(y, _)) if exact => x == y,
        (Value::String(x, _), Value::String(y, _)) => {
            ops::str_cmp(x, y, false, &vm.settings) == Ordering::Equal
        }
        _ => a.as_f64()? == b.as_f64()?,
    })
}

/// The result of an operator, `None` when `step()` has to do it.
fn arithmetic(vm: &Vm, op: Arithmetic, a: &Value, b: &Value) -> Option<Value> {
    match (op, a, b) {
        (Arithmetic::Add, Value::Int { value: x, .. }, Value::Int { value: y, .. }) => {
            return x.checked_add(*y).map(Value::int_put);
        }
        (Arithmetic::Sub, Value::Int { value: x, .. }, Value::Int { value: y, .. }) => {
            return x.checked_sub(*y).map(Value::int_push);
        }
        (Arithmetic::Add, Value::String(x, _), Value::String(y, _)) => {
            return Some(Value::String(x.join(y), false));
        }
        _ if !a.is_numeric() || !b.is_numeric() => return None,
        _ => {}
    }
    // An error is found again by step(), which launches it.
    match op {
        Arithmetic::Add => ops::add(a, b),
        Arithmetic::Sub => ops::sub(a, b, &vm.settings),
        Arithmetic::Mul => ops::mul(a, b, &vm.settings),
        Arithmetic::Div => ops::div(a, b, &vm.settings),
        Arithmetic::Mod => ops::modulo(a, b, &vm.settings),
    }
    .ok()
}

/// The result of a comparison, `None` when `step()` has to do it.
fn test(vm: &Vm, op: Test, a: &Value, b: &Value) -> Option<bool> {
    Some(match op {
        Test::Equal => equal(vm, a, b, false)?,
        Test::ExactEqual => equal(vm, a, b, true)?,
        Test::NotEqual => !equal(vm, a, b, false)?,
        Test::Less => order(vm, a, b)?.is_lt(),
        Test::LessEqual => order(vm, a, b)?.is_le(),
        Test::Greater => order(vm, a, b)?.is_gt(),
        Test::GreaterEqual => order(vm, a, b)?.is_ge(),
        Test::InString => match (a, b) {
            (Value::String(..), Value::String(..)) => ops::instring(a, b).ok()?,
            _ => return None,
        },
        Test::ForUp | Test::ForDown => match (a, b) {
            (Value::Int { value: x, .. }, Value::Int { value: y, .. }) => {
                if matches!(op, Test::ForUp) { x <= y } else { x >= y }
            }
            _ => {
                let (x, y) = (a.as_f64()?, b.as_f64()?);
                if matches!(op, Test::ForUp) { x <= y } else { x >= y }
            }
        },
    })
}

/// The place of `array[index]`, `None` when `step()` has to find it.
fn place(heap: &Heap, base: &Value, index: &Value) -> Option<(rharbour_runtime::ArrayRef, usize)> {
    let (Value::Array(array), Value::Int { value, .. }) = (base, index) else {
        return None;
    };
    let place = usize::try_from(*value).ok()?.checked_sub(1)?;
    match heap.items(*array).get(place)? {
        Value::Ref(_) => None,
        _ => Some((*array, place)),
    }
}

impl Arg {
    fn on_stack(self) -> usize {
        usize::from(matches!(self, Arg::Stack))
    }
}

/// The step of an operator with its operands.
fn operator(op: Option<&Op>, a: Arg, b: Arg, len: u8) -> Option<Step> {
    let arithmetic = |op| Some(Step::Arithmetic { op, a, b, len });
    let test = |op| Some(Step::Test { op, a, b, len });
    match op? {
        Op::Add => arithmetic(Arithmetic::Add),
        Op::Sub => arithmetic(Arithmetic::Sub),
        Op::Mul => arithmetic(Arithmetic::Mul),
        Op::Div => arithmetic(Arithmetic::Div),
        Op::Mod => arithmetic(Arithmetic::Mod),
        Op::Equal => test(Test::Equal),
        Op::ExactEqual => test(Test::ExactEqual),
        Op::NotEqual => test(Test::NotEqual),
        Op::Less => test(Test::Less),
        Op::LessEqual => test(Test::LessEqual),
        Op::Greater => test(Test::Greater),
        Op::GreaterEqual => test(Test::GreaterEqual),
        Op::InString => test(Test::InString),
        Op::Index => Some(Step::Index { a, b, len }),
        Op::IndexStore => Some(Step::IndexStore { a, b, len }),
        _ => None,
    }
}

impl Vm {
    /// The prepared code of a function, made when it runs first.
    fn prepared(&mut self, unit: u32, func: u32) -> Rc<Prepared> {
        if let Some(prepared) = &self.units[unit as usize].prepared[func as usize] {
            return Rc::clone(prepared);
        }
        let prepared = Rc::new(self.prepare(unit, func));
        self.units[unit as usize].prepared[func as usize] = Some(Rc::clone(&prepared));
        prepared
    }

    fn prepare(&self, unit: u32, func: u32) -> Prepared {
        let unit = &self.units[unit as usize];
        let code = &unit.module.functions[func as usize].code;
        let mut constants = Vec::new();
        let mut constant = |value: Value| {
            constants.push(value);
            Arg::Const(constants.len() as u32 - 1)
        };
        // The loads that may join an operator.
        let loads: Vec<Option<Arg>> = code
            .iter()
            .map(|op| {
                Some(match op {
                    Op::PushNil => constant(Value::Nil),
                    Op::PushLogical(v) => constant(Value::Logical(*v)),
                    Op::PushInt(v) => constant(Value::int_const(*v)),
                    Op::PushDate(v) => constant(Value::Date(*v)),
                    Op::PushDouble { value, width, decimals } => constant(Value::Double {
                        value: *value,
                        width: *width,
                        decimals: *decimals,
                    }),
                    Op::PushString(i) => constant(Value::string(&unit.module.strings[*i as usize])),
                    Op::LoadLocal(slot) => Arg::Local(*slot),
                    Op::LoadStatic(i) => Arg::Static(unit.statics as u32 + *i),
                    Op::LoadMemvar(symbol) => Arg::Memvar(unit.symbols[*symbol as usize]),
                    Op::LoadVar(symbol) => Arg::Var(unit.symbols[*symbol as usize]),
                    _ => return None,
                })
            })
            .collect();
        let load = |pc: usize| loads.get(pc).copied().flatten();
        let steps = (0..code.len())
            .map(|pc| {
                // An operator here, or behind the loads of its operands.
                let groups = [
                    load(pc).zip(load(pc + 1)).map(|(a, b)| (a, b, 3)),
                    load(pc).map(|b| (Arg::Stack, b, 2)),
                    Some((Arg::Stack, Arg::Stack, 1)),
                ];
                for (a, b, len) in groups.into_iter().flatten() {
                    if let Some(step) = operator(code.get(pc + usize::from(len) - 1), a, b, len) {
                        return step;
                    }
                }
                // A FOR loop with a constant step.
                if let (Some(a), Some(b), Some(Op::PushInt(by)), Some(Op::ForTest)) =
                    (load(pc), load(pc + 1), code.get(pc + 2), code.get(pc + 3))
                {
                    let op = if *by >= 0 { Test::ForUp } else { Test::ForDown };
                    return Step::Test { op, a, b, len: 4 };
                }
                if let (Op::PushString(_), Some(Arg::Const(i))) = (&code[pc], load(pc)) {
                    return Step::PushText(i);
                }
                if let Some(from) = load(pc) {
                    return Step::Push(from);
                }
                match &code[pc] {
                    Op::StoreLocal(slot) => Step::StoreLocal(*slot),
                    Op::StoreStatic(i) => Step::StoreStatic(unit.statics as u32 + *i),
                    Op::StoreMemvar(symbol) => Step::StoreMemvar(unit.symbols[*symbol as usize]),
                    Op::Dup => Step::Dup,
                    Op::Pop => Step::Pop,
                    Op::ForTest => Step::ForTest,
                    Op::IncDec(increment) => Step::IncDec(*increment),
                    Op::Not => Step::Not,
                    Op::Jump(target) => Step::Jump(*target),
                    Op::JumpFalse(target) => Step::JumpFalse(*target),
                    // The code of a macro has no lines of its own.
                    Op::Line(line) if !unit.is_macro => Step::Line(*line),
                    Op::Call { symbol, argc } => Step::Call {
                        symbol: unit.functions[*symbol as usize],
                        argc: *argc,
                    },
                    Op::Return => Step::Return,
                    _ => Step::Other,
                }
            })
            .collect();
        Prepared {
            steps,
            constants: constants.into(),
        }
    }

    /// The value of an operand; `depth` is its place from the top of the
    /// stack. `None` when `step()` has to load it.
    #[inline(always)]
    fn operand<'a>(
        &'a self,
        arg: Arg,
        depth: usize,
        base: usize,
        constants: &'a [Value],
    ) -> Option<&'a Value> {
        let value = match arg {
            Arg::Stack => &self.stack[self.stack.len() - depth],
            Arg::Local(slot) => &self.stack[base + usize::from(slot)],
            Arg::Static(i) => &self.statics[i as usize],
            Arg::Const(i) => &constants[i as usize],
            Arg::Memvar(symbol) => {
                return Some(self.heap.cell(*self.symbols[symbol as usize].memvar.last()?));
            }
            Arg::Var(symbol) => {
                // A field of the current work area comes first.
                if let Some(area) = self.areas.current_ref() {
                    if area.known_field(symbol) != Some(0) {
                        return None;
                    }
                }
                return Some(self.heap.cell(*self.symbols[symbol as usize].memvar.last()?));
            }
        };
        match value {
            Value::Ref(cell) => Some(self.heap.cell(*cell)),
            value => Some(value),
        }
    }

    /// Runs steps of the active frame, and of PRG functions it calls, up to
    /// one that `step()` has to execute. `Some` is the value of the function
    /// that returned to frame `stop`.
    pub(crate) fn run_fast(&mut self, stop: usize) -> Result<Option<Value>, Unwind> {
        // The debugger stops at lines and looks at the frames.
        if self.debug.is_active() {
            return Ok(None);
        }
        'frame: loop {
            let frame = self.frames.last().expect("a frame is active");
            let (unit, func, base) = (frame.unit, frame.func, frame.base);
            let (mut pc, mut line) = (frame.pc, frame.line);
            let prepared = self.prepared(unit, func);
            let steps = &prepared.steps[..];
            let constants = &prepared.constants[..];
            while let Some(step) = steps.get(pc) {
                match *step {
                    Step::Line(number) => line = number,
                    Step::Push(from) => {
                        let Some(value) = self.operand(from, 1, base, constants) else { break };
                        let value = value.clone();
                        self.stack.push(value);
                    }
                    Step::PushText(i) => {
                        let Value::String(text, _) = &constants[i as usize] else { break };
                        self.stack.push(Value::string(text));
                    }
                    Step::StoreLocal(slot) => {
                        let value = self.pop();
                        Self::write(&mut self.heap, &mut self.stack[base + usize::from(slot)], value);
                    }
                    Step::StoreStatic(i) => {
                        let value = self.pop();
                        Self::write(&mut self.heap, &mut self.statics[i as usize], value);
                    }
                    Step::StoreMemvar(symbol) => {
                        let Some(&cell) = self.symbols[symbol as usize].memvar.last() else { break };
                        let value = self.pop();
                        self.heap.set_cell(cell, value);
                    }
                    Step::Arithmetic { op, a, b, len } => {
                        let (Some(x), Some(y)) = (
                            self.operand(a, 1 + b.on_stack(), base, constants),
                            self.operand(b, 1, base, constants),
                        ) else {
                            break;
                        };
                        let Some(value) = arithmetic(self, op, x, y) else { break };
                        for _ in 0..a.on_stack() + b.on_stack() {
                            self.stack.pop();
                        }
                        pc += usize::from(len);
                        // Most results go straight to a variable.
                        if let Some(Step::StoreLocal(slot)) = steps.get(pc) {
                            Self::write(&mut self.heap, &mut self.stack[base + usize::from(*slot)], value);
                            pc += 1;
                        } else {
                            self.stack.push(value);
                        }
                        continue;
                    }
                    Step::Test { op, a, b, len } => {
                        let (Some(x), Some(y)) = (
                            self.operand(a, 1 + b.on_stack(), base, constants),
                            self.operand(b, 1, base, constants),
                        ) else {
                            break;
                        };
                        let Some(result) = test(self, op, x, y) else { break };
                        for _ in 0..a.on_stack() + b.on_stack() {
                            self.stack.pop();
                        }
                        pc += usize::from(len);
                        // Most results decide a jump right away.
                        if let Some(Step::JumpFalse(target)) = steps.get(pc) {
                            pc = if result { pc + 1 } else { *target as usize };
                        } else {
                            self.stack.push(Value::Logical(result));
                        }
                        continue;
                    }
                    Step::ForTest => {
                        let [.., counter, end, by] = &self.stack[..] else { break };
                        if !counter.is_numeric() || !end.is_numeric() {
                            break;
                        }
                        let Ok(result) = ops::for_test(counter, end, by) else { break };
                        self.stack.truncate(self.stack.len() - 3);
                        self.stack.push(Value::Logical(result));
                    }
                    Step::Index { a, b, len } => {
                        let (Some(from), Some(index)) = (
                            self.operand(a, 1 + b.on_stack(), base, constants),
                            self.operand(b, 1, base, constants),
                        ) else {
                            break;
                        };
                        let Some((array, place)) = place(&self.heap, from, index) else { break };
                        let value = self.heap.items(array)[place].clone();
                        self.stack.truncate(self.stack.len() - a.on_stack() - b.on_stack());
                        self.stack.push(value);
                        pc += usize::from(len);
                        continue;
                    }
                    Step::IndexStore { a, b, len } => {
                        let (Some(to), Some(index)) = (
                            self.operand(a, 1 + b.on_stack(), base, constants),
                            self.operand(b, 1, base, constants),
                        ) else {
                            break;
                        };
                        let Some((array, place)) = place(&self.heap, to, index) else { break };
                        self.stack.truncate(self.stack.len() - a.on_stack() - b.on_stack());
                        let value = self.pop();
                        self.heap.items_mut(array)[place] = value;
                        pc += usize::from(len);
                        continue;
                    }
                    Step::Dup => {
                        let value = self.stack.last().expect("verified").clone();
                        self.stack.push(value);
                    }
                    Step::Pop => {
                        self.stack.pop();
                    }
                    Step::IncDec(increment) => {
                        let Some(value @ Value::Int { .. }) = self.stack.last_mut() else { break };
                        let Ok(next) = ops::inc_dec(value, increment) else { break };
                        *value = next;
                    }
                    Step::Not => {
                        let Some(Value::Logical(value)) = self.stack.last_mut() else { break };
                        *value = !*value;
                    }
                    Step::JumpFalse(target) => {
                        let Some(Value::Logical(value)) = self.stack.last() else { break };
                        let value = *value;
                        self.stack.pop();
                        if !value {
                            pc = target as usize;
                            continue;
                        }
                    }
                    Step::Jump(target) => {
                        // Every loop goes back by a jump; `execute()` reads
                        // the keyboard when the count runs out.
                        if self.polls <= 1 {
                            break;
                        }
                        self.polls -= 1;
                        pc = target as usize;
                        continue;
                    }
                    Step::Call { symbol, argc } => {
                        let Target::Function { unit, func } = self.symbols[symbol as usize].target else {
                            break;
                        };
                        self.keep_place(pc + 1, line);
                        if !matches!(steps.get(pc + 1), Some(Step::Pop)) {
                            self.ret = Value::Nil;
                        }
                        self.enter(unit, func, usize::from(argc))?;
                        // Recursion without a loop lets other threads run.
                        if self.overflow || self.polls <= 1 {
                            return Ok(None);
                        }
                        self.polls -= 1;
                        continue 'frame;
                    }
                    Step::Return => {
                        self.keep_place(pc + 1, line);
                        let value = self.pop();
                        match self.do_return(value, stop) {
                            None => continue 'frame,
                            result => return Ok(result),
                        }
                    }
                    Step::Other => break,
                }
                pc += 1;
            }
            self.keep_place(pc, line);
            return Ok(None);
        }
    }

    fn keep_place(&mut self, pc: usize, line: u32) {
        let frame = self.frames.last_mut().expect("frame");
        frame.pc = pc;
        frame.line = line;
    }

    /// The position of the field a symbol names in the current work area,
    /// 0 when there is none.
    pub(crate) fn field_of(&mut self, symbol: u32) -> usize {
        match self.areas.current() {
            Some(area) => area.field_of_symbol(symbol, &self.symbols[symbol as usize].name),
            None => 0,
        }
    }
}

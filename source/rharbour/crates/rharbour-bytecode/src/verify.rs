//! Bytecode verifier: every index in range, every path ends in `Return`
//! and the stack depth is the same on all paths into an instruction.

use crate::{Module, Op};
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifyError {
    pub function: String,
    pub pc: usize,
    pub message: String,
}

impl fmt::Display for VerifyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "invalid bytecode in {} at {}: {}",
            self.function, self.pc, self.message
        )
    }
}

impl std::error::Error for VerifyError {}

pub fn verify(module: &Module) -> Result<(), VerifyError> {
    if let Some(init) = module.init {
        if init as usize >= module.functions.len() {
            return Err(VerifyError {
                function: String::new(),
                pc: 0,
                message: format!("init function {init} out of range"),
            });
        }
    }
    if let Some((slot, name)) = module.globals.iter().find(|g| g.0 >= module.static_count) {
        return Err(VerifyError {
            function: String::new(),
            pc: 0,
            message: format!("static {slot} of GLOBAL {name} out of range"),
        });
    }
    if let Some(slot) = module.thread_statics.iter().find(|s| **s >= module.static_count) {
        return Err(VerifyError {
            function: String::new(),
            pc: 0,
            message: format!("thread static {slot} out of range"),
        });
    }
    for function in &module.functions {
        let fail = |pc: usize, message: String| VerifyError {
            function: function.name.clone(),
            pc,
            message,
        };
        if function.param_count > function.slot_count {
            return Err(fail(0, "more parameters than slots".into()));
        }
        if let Some(s) = function.captures.iter().find(|s| **s >= function.slot_count) {
            return Err(fail(0, format!("captured slot {s} out of range")));
        }
        let code = &function.code;
        let mut depth: Vec<Option<u32>> = vec![None; code.len()];
        let mut work = vec![(0usize, 0u32)];
        while let Some((pc, current)) = work.pop() {
            let Some(op) = code.get(pc) else {
                return Err(fail(
                    pc,
                    "execution runs past the end of the function".into(),
                ));
            };
            match depth[pc] {
                Some(known) if known == current => continue,
                Some(known) => {
                    return Err(fail(
                        pc,
                        format!("stack depth {current} differs from {known}"),
                    ))
                }
                None => depth[pc] = Some(current),
            }
            match op {
                Op::PushString(i) if *i as usize >= module.strings.len() => {
                    return Err(fail(pc, format!("string {i} out of range")))
                }
                Op::Call { symbol, .. } | Op::Send { symbol, .. } | Op::PushFunc(symbol)
                | Op::CallList(symbol) | Op::SendList(symbol)
                    if *symbol as usize >= module.symbols.len() =>
                {
                    return Err(fail(pc, format!("symbol {symbol} out of range")))
                }
                Op::LoadLocal(s) | Op::StoreLocal(s) | Op::RefLocal(s)
                    if *s >= function.slot_count =>
                {
                    return Err(fail(pc, format!("slot {s} out of range")))
                }
                Op::LoadStatic(i) | Op::StoreStatic(i) | Op::RefStatic(i)
                    if *i >= module.static_count =>
                {
                    return Err(fail(pc, format!("static {i} out of range")))
                }
                Op::LoadMemvar(i)
                | Op::StoreMemvar(i)
                | Op::RefMemvar(i)
                | Op::MemvarPrivate(i)
                | Op::MemvarPublic(i)
                | Op::MemvarParam { symbol: i, .. }
                | Op::LoadVar(i)
                | Op::LoadField(i)
                | Op::StoreField(i)
                | Op::LoadAliasedVar(i)
                | Op::StoreAliasedVar(i)
                | Op::SelectAlias(i)
                | Op::LoadAliasedField { alias: i, .. }
                | Op::StoreAliasedField { alias: i, .. }
                    if *i as usize >= module.symbols.len() =>
                {
                    return Err(fail(pc, format!("symbol {i} out of range")))
                }
                Op::LoadAliasedField { field, .. } | Op::StoreAliasedField { field, .. }
                    if *field as usize >= module.symbols.len() =>
                {
                    return Err(fail(pc, format!("symbol {field} out of range")))
                }
                Op::MakeBlock { func, captures } => {
                    let Some(block) = module.functions.get(*func as usize) else {
                        return Err(fail(pc, format!("block function {func} out of range")));
                    };
                    if captures.len() != block.captures.len() {
                        return Err(fail(pc, "capture count does not match the block".into()));
                    }
                    if let Some(s) = captures.iter().find(|s| **s >= function.slot_count) {
                        return Err(fail(pc, format!("slot {s} out of range")));
                    }
                }
                Op::Jump(t)
                | Op::JumpFalse(t)
                | Op::SeqBegin { recover: t, .. }
                | Op::GuardBegin { finally: t, .. }
                    if *t as usize >= code.len() =>
                {
                    return Err(fail(pc, format!("jump target {t} out of range")))
                }
                _ => {}
            }
            let (pop, push) = op.stack_effect();
            let after = current
                .checked_sub(pop)
                .ok_or_else(|| fail(pc, "stack underflow".into()))?
                + push;
            match op {
                Op::Return => {
                    if after != 0 {
                        return Err(fail(
                            pc,
                            format!("{after} values left on the stack at return"),
                        ));
                    }
                }
                Op::Jump(t) => work.push((*t as usize, after)),
                Op::JumpFalse(t) | Op::GuardBegin { finally: t, .. } => {
                    work.push((*t as usize, after));
                    work.push((pc + 1, after));
                }
                // The recover code starts with the BREAK value pushed.
                Op::SeqBegin { recover, .. } => {
                    work.push((*recover as usize, after + 1));
                    work.push((pc + 1, after));
                }
                _ => work.push((pc + 1, after)),
            }
        }
    }
    Ok(())
}

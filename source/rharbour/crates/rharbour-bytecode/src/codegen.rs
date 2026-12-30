//! Code generation: lays out IR blocks in order and resolves jumps.

use crate::{Function, Module, Op};
use rharbour_ir::{self as ir, BinaryOp, Inst, Terminator, UnaryOp, Var};
use std::collections::HashMap;

#[derive(Default)]
struct Pools {
    strings: Vec<Vec<u8>>,
    string_index: HashMap<Vec<u8>, u32>,
    symbols: Vec<String>,
    symbol_index: HashMap<String, u32>,
}

impl Pools {
    fn string(&mut self, bytes: &[u8]) -> u32 {
        if let Some(&index) = self.string_index.get(bytes) {
            return index;
        }
        let index = self.strings.len() as u32;
        self.strings.push(bytes.to_vec());
        self.string_index.insert(bytes.to_vec(), index);
        index
    }

    fn symbol(&mut self, name: &str) -> u32 {
        if let Some(&index) = self.symbol_index.get(name) {
            return index;
        }
        let index = self.symbols.len() as u32;
        self.symbols.push(name.to_string());
        self.symbol_index.insert(name.to_string(), index);
        index
    }
}

/// Generates bytecode for a validated IR program.
pub fn generate(program: &ir::Program, source_name: &str) -> Module {
    let mut pools = Pools::default();
    let functions = program
        .functions
        .iter()
        .map(|f| function(f, &mut pools))
        .collect();
    Module {
        source_name: source_name.to_string(),
        codepage: None,
        strings: pools.strings,
        symbols: pools.symbols,
        static_count: program.static_count,
        globals: program.globals.clone(),
        thread_statics: program.thread_statics.clone(),
        init: program.init,
        functions,
        debug: None,
    }
}

fn binary(op: BinaryOp) -> Op {
    match op {
        BinaryOp::Add => Op::Add,
        BinaryOp::Sub => Op::Sub,
        BinaryOp::Mul => Op::Mul,
        BinaryOp::Div => Op::Div,
        BinaryOp::Mod => Op::Mod,
        BinaryOp::Pow => Op::Pow,
        BinaryOp::Eq => Op::Equal,
        BinaryOp::ExactEq => Op::ExactEqual,
        BinaryOp::NotEq => Op::NotEqual,
        BinaryOp::Lt => Op::Less,
        BinaryOp::Le => Op::LessEqual,
        BinaryOp::Gt => Op::Greater,
        BinaryOp::Ge => Op::GreaterEqual,
        BinaryOp::In => Op::InString,
        BinaryOp::BitAnd => Op::BitAnd,
        BinaryOp::BitOr => Op::BitOr,
        BinaryOp::BitXor => Op::BitXor,
        BinaryOp::ShiftLeft => Op::ShiftLeft,
        BinaryOp::ShiftRight => Op::ShiftRight,
        BinaryOp::And | BinaryOp::Or => unreachable!(".AND./.OR. are lowered to branches"),
    }
}

fn function(f: &ir::Function, pools: &mut Pools) -> Function {
    let mut code = Vec::new();
    let mut starts = vec![0u32; f.blocks.len()];
    // Jumps are emitted with block ids and patched once every start is known.
    let mut patches: Vec<usize> = Vec::new();
    for (index, block) in f.blocks.iter().enumerate() {
        starts[index] = code.len() as u32;
        for inst in &block.insts {
            match inst {
                Inst::PushNil => code.push(Op::PushNil),
                Inst::PushReturn => code.push(Op::PushReturn),
                Inst::PushLogical(v) => code.push(Op::PushLogical(*v)),
                Inst::PushInt(v) => code.push(Op::PushInt(*v)),
                Inst::PushDate(v) => code.push(Op::PushDate(*v)),
                Inst::PushDouble {
                    value,
                    width,
                    decimals,
                } => code.push(Op::PushDouble {
                    value: *value,
                    width: *width,
                    decimals: *decimals,
                }),
                Inst::PushString(bytes) => code.push(Op::PushString(pools.string(bytes))),
                Inst::Load(Var::Local(slot)) => code.push(Op::LoadLocal(*slot)),
                Inst::Load(Var::Static(i)) => code.push(Op::LoadStatic(*i)),
                Inst::Load(Var::Memvar(name)) => code.push(Op::LoadMemvar(pools.symbol(name))),
                Inst::Store(Var::Local(slot)) => code.push(Op::StoreLocal(*slot)),
                Inst::Store(Var::Static(i)) => code.push(Op::StoreStatic(*i)),
                Inst::Store(Var::Memvar(name)) => code.push(Op::StoreMemvar(pools.symbol(name))),
                Inst::PushRef(Var::Local(slot)) => code.push(Op::RefLocal(*slot)),
                Inst::PushRef(Var::Static(i)) => code.push(Op::RefStatic(*i)),
                Inst::PushRef(Var::Memvar(name)) => code.push(Op::RefMemvar(pools.symbol(name))),
                Inst::Load(Var::Unknown(name)) => code.push(Op::LoadVar(pools.symbol(name))),
                // An undeclared variable is assigned and passed as a memvar.
                Inst::Store(Var::Unknown(name)) => code.push(Op::StoreMemvar(pools.symbol(name))),
                Inst::PushRef(Var::Unknown(name)) => {
                    code.push(Op::RefMemvar(pools.symbol(name)))
                }
                Inst::Load(Var::Field { alias: None, name }) => {
                    code.push(Op::LoadField(pools.symbol(name)))
                }
                Inst::Store(Var::Field { alias: None, name }) => {
                    code.push(Op::StoreField(pools.symbol(name)))
                }
                Inst::Load(Var::Field {
                    alias: Some(alias),
                    name,
                }) => code.push(Op::LoadAliasedField {
                    alias: pools.symbol(alias),
                    field: pools.symbol(name),
                }),
                Inst::Store(Var::Field {
                    alias: Some(alias),
                    name,
                }) => code.push(Op::StoreAliasedField {
                    alias: pools.symbol(alias),
                    field: pools.symbol(name),
                }),
                // Rejected by the semantic analysis; a field is passed by value.
                Inst::PushRef(var @ Var::Field { .. }) => {
                    code.push(match var {
                        Var::Field {
                            alias: Some(alias),
                            name,
                        } => Op::LoadAliasedField {
                            alias: pools.symbol(alias),
                            field: pools.symbol(name),
                        },
                        Var::Field { name, .. } => Op::LoadField(pools.symbol(name)),
                        _ => unreachable!(),
                    })
                }
                Inst::PushArea => code.push(Op::PushArea),
                Inst::SelectAlias(name) => code.push(Op::SelectAlias(pools.symbol(name))),
                Inst::SelectArea => code.push(Op::SelectArea),
                Inst::SwapArea => code.push(Op::SwapArea),
                Inst::LoadAliased(name) => code.push(Op::LoadAliasedVar(pools.symbol(name))),
                Inst::StoreAliased(name) => code.push(Op::StoreAliasedVar(pools.symbol(name))),
                Inst::MakeBlock { func, captures } => code.push(Op::MakeBlock {
                    func: *func,
                    captures: captures.clone(),
                }),
                Inst::MemvarCreate { name, public } => {
                    let symbol = pools.symbol(name);
                    code.push(if *public {
                        Op::MemvarPublic(symbol)
                    } else {
                        Op::MemvarPrivate(symbol)
                    });
                }
                Inst::MemvarParam { name, index } => code.push(Op::MemvarParam {
                    symbol: pools.symbol(name),
                    index: *index,
                }),
                Inst::Dup => code.push(Op::Dup),
                Inst::Dup2 => code.push(Op::Dup2),
                Inst::ArrayNew(n) => code.push(Op::ArrayNew(*n)),
                Inst::PushParams { by_ref } => code.push(Op::PushParams { by_ref: *by_ref }),
                Inst::MacroList => code.push(Op::MacroList),
                Inst::ListAdd => code.push(Op::ListAdd),
                Inst::ListJoin => code.push(Op::ListJoin),
                Inst::CallList(name) => code.push(Op::CallList(pools.symbol(name))),
                Inst::SendList(name) => code.push(Op::SendList(pools.symbol(name))),
                Inst::MacroCallList => code.push(Op::MacroCallList),
                Inst::IndexList => code.push(Op::IndexList),
                Inst::Index => code.push(Op::Index),
                Inst::IndexStore => code.push(Op::IndexStore),
                Inst::IndexStoreKeep => code.push(Op::IndexStoreKeep),
                Inst::Pop => code.push(Op::Pop),
                Inst::Unary(UnaryOp::Neg) => code.push(Op::Negate),
                Inst::IncDec(increment) => code.push(Op::IncDec(*increment)),
                Inst::Unary(UnaryOp::Not) => code.push(Op::Not),
                // Unary plus generates no code, as in the xHarbour compiler.
                Inst::Unary(UnaryOp::Plus) => {}
                Inst::Binary(op) => code.push(binary(*op)),
                Inst::ForTest => code.push(Op::ForTest),
                Inst::SwitchCase(v) => code.push(Op::SwitchCase(*v)),
                Inst::PushFunc(name) => code.push(Op::PushFunc(pools.symbol(name))),
                Inst::Call { name, argc } => code.push(Op::Call {
                    symbol: pools.symbol(name),
                    argc: *argc,
                }),
                Inst::Send { name, argc } => code.push(Op::Send {
                    symbol: pools.symbol(name),
                    argc: *argc,
                }),
                Inst::SeqEnd => code.push(Op::SeqEnd),
                Inst::GuardEnd => code.push(Op::GuardEnd),
                Inst::EndFinally => code.push(Op::EndFinally),
                Inst::MacroPush => code.push(Op::MacroPush),
                Inst::MacroPop => code.push(Op::MacroPop),
                Inst::MacroCall(argc) => code.push(Op::MacroCall(*argc)),
                Inst::MacroText => code.push(Op::MacroText),
                Inst::MacroDeclare { public } => code.push(Op::MacroDeclare { public: *public }),
                Inst::Line(line) => {
                    if !matches!(code.last(), Some(Op::Line(_)))
                        || index_is_block_start(&starts, index, code.len())
                    {
                        code.push(Op::Line(*line));
                    } else if let Some(Op::Line(last)) = code.last_mut() {
                        *last = *line;
                    }
                }
            }
        }
        let next = index as u32 + 1;
        match &block.term {
            Terminator::Jump(target) => {
                if target.0 != next {
                    patches.push(code.len());
                    code.push(Op::Jump(target.0));
                }
            }
            Terminator::Branch {
                then_block,
                else_block,
            } => {
                patches.push(code.len());
                code.push(Op::JumpFalse(else_block.0));
                if then_block.0 != next {
                    patches.push(code.len());
                    code.push(Op::Jump(then_block.0));
                }
            }
            Terminator::Return => code.push(Op::Return),
            Terminator::SeqBegin {
                body,
                recover,
                is_try,
            } => {
                patches.push(code.len());
                code.push(Op::SeqBegin {
                    recover: recover.0,
                    is_try: *is_try,
                });
                if body.0 != next {
                    patches.push(code.len());
                    code.push(Op::Jump(body.0));
                }
            }
            Terminator::GuardBegin { body, finally, always } => {
                patches.push(code.len());
                code.push(Op::GuardBegin { finally: finally.0, always: *always });
                if body.0 != next {
                    patches.push(code.len());
                    code.push(Op::Jump(body.0));
                }
            }
        }
    }
    for at in patches {
        match &mut code[at] {
            Op::Jump(target)
            | Op::JumpFalse(target)
            | Op::SeqBegin {
                recover: target, ..
            }
            | Op::GuardBegin { finally: target, .. } => *target = starts[*target as usize],
            _ => unreachable!(),
        }
    }
    Function {
        name: f.name.clone(),
        is_static: f.is_static,
        phase: f.phase,
        param_count: f.param_count,
        slot_count: f.slot_count,
        captures: f.captures.clone(),
        line: f.line,
        code,
    }
}

/// A `Line` at the very start of a block must stay: jumps land there.
fn index_is_block_start(starts: &[u32], block: usize, len: usize) -> bool {
    starts[block] as usize == len
}

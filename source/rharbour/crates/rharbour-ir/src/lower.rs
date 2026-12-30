use crate::*;
use rharbour_sema::hir;

/// Lowers a resolved program to IR.
pub fn lower(program: &hir::Program) -> Program {
    Program {
        functions: program.functions.iter().map(lower_function).collect(),
        static_count: program.static_count,
        globals: program.globals.clone(),
        thread_statics: program.thread_statics.clone(),
        init: program.init,
    }
}

struct Loop {
    continue_to: BlockId,
    break_to: BlockId,
    /// False for SWITCH, which EXIT leaves but LOOP passes through.
    can_loop: bool,
}

struct Builder {
    blocks: Vec<Block>,
    current: BlockId,
    loops: Vec<Loop>,
}

fn lower_function(function: &hir::Function) -> Function {
    let mut b = Builder {
        blocks: Vec::new(),
        current: BlockId(0),
        loops: Vec::new(),
    };
    b.current = b.new_block();
    b.stmts(&function.body);
    b.emit(Inst::PushReturn);
    b.terminate(Terminator::Return);
    Function {
        name: function.name.clone(),
        is_static: function.is_static,
        phase: function.phase,
        captures: function.captures.clone(),
        param_count: function.param_count,
        slot_count: function.slots.len() as u16,
        line: function.line,
        blocks: b.blocks,
    }
}

impl Builder {
    fn new_block(&mut self) -> BlockId {
        self.blocks.push(Block {
            insts: Vec::new(),
            term: Terminator::Return,
        });
        BlockId(self.blocks.len() as u32 - 1)
    }

    fn emit(&mut self, inst: Inst) {
        self.blocks[self.current.0 as usize].insts.push(inst);
    }

    /// Ends the current block and continues in a fresh one, which stays
    /// unreachable unless something jumps to it.
    fn terminate(&mut self, term: Terminator) {
        self.blocks[self.current.0 as usize].term = term;
        self.current = self.new_block();
    }

    fn switch_to(&mut self, block: BlockId) {
        self.current = block;
    }

    fn stmts(&mut self, stmts: &[hir::Stmt]) {
        for stmt in stmts {
            self.stmt(stmt);
        }
    }

    fn stmt(&mut self, stmt: &hir::Stmt) {
        self.emit(Inst::Line(stmt.line));
        match &stmt.kind {
            hir::StmtKind::Expr(expr) => {
                self.expr(expr);
                self.emit(Inst::Pop);
            }
            hir::StmtKind::If {
                branches,
                else_branch,
            } => {
                let join = self.new_block();
                for (cond, body) in branches {
                    self.expr(cond);
                    let then_block = self.new_block();
                    let else_block = self.new_block();
                    self.terminate(Terminator::Branch {
                        then_block,
                        else_block,
                    });
                    self.switch_to(then_block);
                    self.stmts(body);
                    self.terminate(Terminator::Jump(join));
                    self.switch_to(else_block);
                }
                self.stmts(else_branch);
                self.terminate(Terminator::Jump(join));
                self.switch_to(join);
            }
            hir::StmtKind::While { cond, body } => {
                let head = self.new_block();
                let body_block = self.new_block();
                let exit = self.new_block();
                self.terminate(Terminator::Jump(head));
                self.switch_to(head);
                self.expr(cond);
                self.terminate(Terminator::Branch {
                    then_block: body_block,
                    else_block: exit,
                });
                self.switch_to(body_block);
                self.loops.push(Loop {
                    continue_to: head,
                    break_to: exit,
                    can_loop: true,
                });
                self.stmts(body);
                self.loops.pop();
                self.terminate(Terminator::Jump(head));
                self.switch_to(exit);
            }
            hir::StmtKind::Switch {
                slot,
                value,
                cases,
                default,
            } => {
                // value → slot; each CASE tests the slot and jumps to its
                // body or the next test; a body falls through to the next
                // body, the last one to DEFAULT.
                let slot = Var::Local(*slot);
                let exit = self.new_block();
                let bodies: Vec<BlockId> = cases.iter().map(|_| self.new_block()).collect();
                let default_block = self.new_block();
                self.expr(value);
                self.emit(Inst::Store(slot.clone()));
                // A string CASE of another length than one (Harbour) makes
                // every test a call of __SWITCHEQ(), which compares like
                // Harbour's SWITCH: no error for a value of another type.
                let harbour = cases
                    .iter()
                    .any(|(c, _, _)| matches!(c, hir::SwitchConst::Str(_)));
                for (i, (constant, line, _)) in cases.iter().enumerate() {
                    let next_test = self.new_block();
                    self.emit(Inst::Line(*line));
                    self.emit(Inst::Load(slot.clone()));
                    match constant {
                        hir::SwitchConst::Int(n) | hir::SwitchConst::Char(n, _) if !harbour => {
                            self.emit(Inst::SwitchCase(*n));
                        }
                        _ => {
                            let kind = match constant {
                                hir::SwitchConst::Int(n) => hir::ExprKind::Int(*n),
                                hir::SwitchConst::Char(_, text) | hir::SwitchConst::Str(text) => {
                                    hir::ExprKind::String(text.clone())
                                }
                            };
                            self.expr(&hir::Expr {
                                kind,
                                span: value.span,
                            });
                            self.emit(Inst::Call {
                                name: "__SWITCHEQ".into(),
                                argc: 2,
                            });
                        }
                    }
                    self.terminate(Terminator::Branch {
                        then_block: bodies[i],
                        else_block: next_test,
                    });
                    self.switch_to(next_test);
                }
                self.terminate(Terminator::Jump(default_block));
                self.loops.push(Loop {
                    continue_to: exit,
                    break_to: exit,
                    can_loop: false,
                });
                for (i, (_, _, body)) in cases.iter().enumerate() {
                    self.switch_to(bodies[i]);
                    self.stmts(body);
                    let next = bodies.get(i + 1).copied().unwrap_or(default_block);
                    self.terminate(Terminator::Jump(next));
                }
                self.switch_to(default_block);
                self.stmts(default);
                self.loops.pop();
                self.terminate(Terminator::Jump(exit));
                self.switch_to(exit);
            }
            hir::StmtKind::MemvarDecl { public, vars } => {
                // Initial values first, then the variables, then the
                // values are popped into them in reverse order.
                for (_, init) in vars {
                    if let Some(init) = init {
                        self.expr(init);
                    }
                }
                for (name, _) in vars {
                    self.emit(Inst::MemvarCreate {
                        name: name.clone(),
                        public: *public,
                    });
                }
                for (name, init) in vars.iter().rev() {
                    if init.is_some() {
                        self.emit(Inst::Store(Var::Memvar(name.clone())));
                    }
                }
            }
            hir::StmtKind::Parameters(names) => {
                for (index, name) in names.iter().enumerate() {
                    self.emit(Inst::MemvarParam {
                        name: name.clone(),
                        index: index as u16,
                    });
                }
            }
            hir::StmtKind::For {
                var,
                start,
                end,
                step,
                body,
            } => {
                let test = self.new_block();
                let body_block = self.new_block();
                let next = self.new_block();
                let exit = self.new_block();
                self.expr(start);
                self.emit(Inst::Store(var.clone()));
                self.terminate(Terminator::Jump(test));

                self.switch_to(test);
                self.emit(Inst::Load(var.clone()));
                self.expr(end);
                match step {
                    Some(step) => {
                        self.expr(step);
                        self.emit(Inst::ForTest);
                    }
                    None => self.emit(Inst::Binary(BinaryOp::Le)),
                }
                self.terminate(Terminator::Branch {
                    then_block: body_block,
                    else_block: exit,
                });

                self.switch_to(body_block);
                self.loops.push(Loop {
                    continue_to: next,
                    break_to: exit,
                    can_loop: true,
                });
                self.stmts(body);
                self.loops.pop();
                self.terminate(Terminator::Jump(next));

                self.switch_to(next);
                self.emit(Inst::Load(var.clone()));
                match step {
                    Some(step) => self.expr(step),
                    None => self.emit(Inst::PushInt(1)),
                }
                self.emit(Inst::Binary(BinaryOp::Add));
                self.emit(Inst::Store(var.clone()));
                self.terminate(Terminator::Jump(test));
                self.switch_to(exit);
            }
            hir::StmtKind::Exit | hir::StmtKind::Loop => {
                // Sema reports EXIT/LOOP outside a loop; lowering then ignores it.
                let target = if matches!(stmt.kind, hir::StmtKind::Exit) {
                    self.loops.last().map(|l| l.break_to)
                } else {
                    self.loops.iter().rev().find(|l| l.can_loop).map(|l| l.continue_to)
                };
                if let Some(target) = target {
                    self.terminate(Terminator::Jump(target));
                }
            }
            hir::StmtKind::Return(value) => {
                match value {
                    Some(value) => self.expr(value),
                    None => self.emit(Inst::PushReturn),
                }
                self.terminate(Terminator::Return);
            }
            hir::StmtKind::Sequence { body, recover } => {
                let end = self.new_block();
                self.protected(body, false, end);
                match recover {
                    Some(handler) => self.handler(handler),
                    None => self.emit(Inst::Pop),
                }
                self.terminate(Terminator::Jump(end));
                self.switch_to(end);
            }
            hir::StmtKind::Try {
                body,
                catch,
                finally,
                is_try,
            } => {
                let end = self.new_block();
                let after = self.new_block();
                let finally_block = finally.as_ref().map(|_| {
                    let guarded = self.new_block();
                    let finally_block = self.new_block();
                    self.terminate(Terminator::GuardBegin {
                        body: guarded,
                        finally: finally_block,
                        always: !*is_try,
                    });
                    self.switch_to(guarded);
                    finally_block
                });
                self.protected(body, *is_try, after);
                match catch {
                    Some(handler) => self.handler(handler),
                    None => {
                        // Without CATCH the error goes on after FINALLY.
                        self.emit(Inst::Call {
                            name: "BREAK".into(),
                            argc: 1,
                        });
                        self.emit(Inst::Pop);
                    }
                }
                self.terminate(Terminator::Jump(after));
                self.switch_to(after);
                if let (Some(finally_block), Some(finally)) = (finally_block, finally) {
                    self.emit(Inst::GuardEnd);
                    self.terminate(Terminator::Jump(finally_block));
                    self.switch_to(finally_block);
                    self.stmts(finally);
                    self.emit(Inst::EndFinally);
                }
                self.terminate(Terminator::Jump(end));
                self.switch_to(end);
            }
            hir::StmtKind::MacroDecl { public, names } => {
                for name in names {
                    self.expr(name);
                    self.emit(Inst::MacroDeclare { public: *public });
                }
            }
        }
    }

    /// Emits a SEQUENCE or TRY body that continues in `next`, and switches
    /// to the recover block, which starts with the BREAK value pushed.
    fn protected(&mut self, body: &[hir::Stmt], is_try: bool, next: BlockId) {
        let body_block = self.new_block();
        let recover = self.new_block();
        self.terminate(Terminator::SeqBegin {
            body: body_block,
            recover,
            is_try,
        });
        self.switch_to(body_block);
        self.stmts(body);
        self.emit(Inst::SeqEnd);
        self.terminate(Terminator::Jump(next));
        self.switch_to(recover);
    }

    fn handler(&mut self, handler: &hir::Handler) {
        match &handler.var {
            Some(var) => self.emit(Inst::Store(var.clone())),
            None => self.emit(Inst::Pop),
        }
        self.stmts(&handler.body);
    }

    /// Pushes call arguments and returns their number. When their number
    /// is known only at run time (`...` or a macro among them), they are
    /// pushed as one array and the result is `None`.
    fn args(&mut self, args: &[hir::Expr]) -> Option<u16> {
        if args.iter().any(hir::Expr::is_list) {
            self.list(args);
            return None;
        }
        for arg in args {
            self.expr(arg);
        }
        Some(args.len() as u16)
    }

    /// Pushes an array of the values, with the items of the lists among
    /// them in their place.
    fn list(&mut self, items: &[hir::Expr]) {
        let plain = items.iter().take_while(|e| !e.is_list()).count();
        for item in &items[..plain] {
            self.expr(item);
        }
        self.emit(Inst::ArrayNew(plain as u32));
        for item in &items[plain..] {
            self.expr(item);
            self.emit(if item.is_list() { Inst::ListJoin } else { Inst::ListAdd });
        }
    }

    /// Pushes an array index; a list indexes the base below it with its
    /// first items.
    fn index(&mut self, index: &hir::Expr) {
        self.expr(index);
        if index.is_list() {
            self.emit(Inst::IndexList);
        }
    }

    /// `++` or `--` of the value on the stack; for a postfix one the old
    /// value is then computed back from the stored one.
    fn inc_dec(&mut self, increment: bool, store: Inst, prefix: bool) {
        self.emit(Inst::IncDec(increment));
        self.emit(store);
        if !prefix {
            self.emit(Inst::IncDec(!increment));
        }
    }

    fn expr(&mut self, expr: &hir::Expr) {
        match &expr.kind {
            hir::ExprKind::Nil => self.emit(Inst::PushNil),
            hir::ExprKind::Logical(v) => self.emit(Inst::PushLogical(*v)),
            hir::ExprKind::Int(v) => self.emit(Inst::PushInt(*v)),
            hir::ExprKind::Date(v) => self.emit(Inst::PushDate(*v)),
            hir::ExprKind::Double {
                value,
                width,
                decimals,
            } => self.emit(Inst::PushDouble {
                value: *value,
                width: *width,
                decimals: *decimals,
            }),
            hir::ExprKind::String(s) => self.emit(Inst::PushString(s.clone())),
            hir::ExprKind::Var(var) => self.emit(Inst::Load(var.clone())),
            hir::ExprKind::Ref(var) => self.emit(Inst::PushRef(var.clone())),
            hir::ExprKind::FuncRef(name) => self.emit(Inst::PushFunc(name.clone())),
            hir::ExprKind::Block { func, captures } => self.emit(Inst::MakeBlock {
                func: *func,
                captures: captures.clone(),
            }),
            hir::ExprKind::AssignVar { var, op, value } => {
                if let Some(op) = op {
                    self.emit(Inst::Load(var.clone()));
                    self.expr(value);
                    self.emit(Inst::Binary(*op));
                } else {
                    self.expr(value);
                }
                self.emit(Inst::Dup);
                self.emit(Inst::Store(var.clone()));
            }
            hir::ExprKind::IncDec {
                var,
                increment,
                prefix,
            } => {
                self.emit(Inst::Load(var.clone()));
                if !*prefix {
                    self.emit(Inst::Dup);
                }
                self.emit(Inst::IncDec(*increment));
                if *prefix {
                    self.emit(Inst::Dup);
                }
                self.emit(Inst::Store(var.clone()));
            }
            hir::ExprKind::Params { by_ref } => self.emit(Inst::PushParams { by_ref: *by_ref }),
            hir::ExprKind::Spread(array) => self.expr(array),
            hir::ExprKind::MacroList(text) => {
                self.expr(text);
                self.emit(Inst::MacroList);
            }
            hir::ExprKind::Array(items) if items.iter().any(hir::Expr::is_list) => {
                self.list(items);
            }
            hir::ExprKind::Array(items) => {
                for item in items {
                    self.expr(item);
                }
                self.emit(Inst::ArrayNew(items.len() as u32));
            }
            hir::ExprKind::Index { base, index } => {
                self.expr(base);
                self.index(index);
                self.emit(Inst::Index);
            }
            // `a[i] := v` evaluates the value first, as the xHarbour compiler does.
            hir::ExprKind::AssignIndex {
                base,
                index,
                op: None,
                value,
            } => {
                self.expr(value);
                self.emit(Inst::Dup);
                self.expr(base);
                self.index(index);
                self.emit(Inst::IndexStore);
            }
            hir::ExprKind::AssignIndex {
                base,
                index,
                op: Some(op),
                value,
            } => {
                self.expr(base);
                self.index(index);
                self.emit(Inst::Dup2);
                self.emit(Inst::Index);
                self.expr(value);
                self.emit(Inst::Binary(*op));
                self.emit(Inst::IndexStoreKeep);
            }
            hir::ExprKind::IncDecIndex {
                base,
                index,
                increment,
                prefix,
            } => {
                self.expr(base);
                self.index(index);
                self.emit(Inst::Dup2);
                self.emit(Inst::Index);
                self.emit(Inst::IncDec(*increment));
                self.emit(Inst::IndexStoreKeep);
                if !*prefix {
                    // The old value of the element.
                    self.emit(Inst::IncDec(!*increment));
                }
            }
            hir::ExprKind::List(items) => {
                let (last, rest) = items.split_last().expect("non-empty list");
                for item in rest {
                    self.expr(item);
                    self.emit(Inst::Pop);
                }
                self.expr(last);
            }
            hir::ExprKind::IIf {
                cond,
                then_expr,
                else_expr,
            } => {
                let then_block = self.new_block();
                let else_block = self.new_block();
                let join = self.new_block();
                self.expr(cond);
                self.terminate(Terminator::Branch {
                    then_block,
                    else_block,
                });
                self.switch_to(then_block);
                self.expr(then_expr);
                self.terminate(Terminator::Jump(join));
                self.switch_to(else_block);
                self.expr(else_expr);
                self.terminate(Terminator::Jump(join));
                self.switch_to(join);
            }
            hir::ExprKind::Call { name, args } => {
                let name = name.clone();
                let call = match self.args(args) {
                    Some(argc) => Inst::Call { name, argc },
                    None => Inst::CallList(name),
                };
                self.emit(call);
            }
            hir::ExprKind::Unary { op, expr } => {
                self.expr(expr);
                self.emit(Inst::Unary(*op));
            }
            hir::ExprKind::Binary {
                op: op @ (BinaryOp::And | BinaryOp::Or),
                left,
                right,
            } => {
                // Short-circuit: the left value decides unless the right one is needed.
                let rhs = self.new_block();
                let join = self.new_block();
                self.expr(left);
                self.emit(Inst::Dup);
                let term = if *op == BinaryOp::And {
                    Terminator::Branch {
                        then_block: rhs,
                        else_block: join,
                    }
                } else {
                    Terminator::Branch {
                        then_block: join,
                        else_block: rhs,
                    }
                };
                self.terminate(term);
                self.switch_to(rhs);
                self.emit(Inst::Pop);
                self.expr(right);
                self.terminate(Terminator::Jump(join));
                self.switch_to(join);
            }
            hir::ExprKind::Binary { op, left, right } => {
                self.expr(left);
                self.expr(right);
                self.emit(Inst::Binary(*op));
            }
            hir::ExprKind::Macro(name) => {
                self.expr(name);
                self.emit(Inst::MacroPush);
            }
            hir::ExprKind::AssignMacro { name, op, value } => {
                self.expr(name);
                if let Some(op) = op {
                    self.emit(Inst::Dup);
                    self.emit(Inst::MacroPush);
                    self.expr(value);
                    self.emit(Inst::Binary(*op));
                } else {
                    self.expr(value);
                }
                self.emit(Inst::MacroPop);
            }
            hir::ExprKind::IncDecMacro {
                name,
                increment,
                prefix,
            } => {
                self.expr(name);
                self.emit(Inst::Dup);
                self.emit(Inst::MacroPush);
                self.inc_dec(*increment, Inst::MacroPop, *prefix);
            }
            hir::ExprKind::MacroCall { name, args } => {
                self.expr(name);
                let call = self.args(args).map_or(Inst::MacroCallList, Inst::MacroCall);
                self.emit(call);
            }
            hir::ExprKind::MacroText(text) => {
                self.emit(Inst::PushString(text.clone()));
                self.emit(Inst::MacroText);
            }
            hir::ExprKind::AliasField { alias, name } => {
                self.expr(alias);
                self.emit(Inst::LoadAliased(name.clone()));
            }
            hir::ExprKind::AssignAliasField {
                alias,
                name,
                op,
                value,
            } => {
                self.expr(alias);
                if let Some(op) = op {
                    self.emit(Inst::Dup);
                    self.emit(Inst::LoadAliased(name.clone()));
                    self.expr(value);
                    self.emit(Inst::Binary(*op));
                } else {
                    self.expr(value);
                }
                self.emit(Inst::StoreAliased(name.clone()));
            }
            hir::ExprKind::IncDecAliasField {
                alias,
                name,
                increment,
                prefix,
            } => {
                self.expr(alias);
                self.emit(Inst::Dup);
                self.emit(Inst::LoadAliased(name.clone()));
                self.inc_dec(*increment, Inst::StoreAliased(name.clone()), *prefix);
            }
            // PUSHALIAS, the alias, POPALIAS, the expression, SWAPALIAS.
            hir::ExprKind::Aliased { area, expr } => {
                self.emit(Inst::PushArea);
                match area {
                    hir::Area::Name(name) => self.emit(Inst::SelectAlias(name.clone())),
                    hir::Area::Expr(alias) => {
                        self.expr(alias);
                        self.emit(Inst::SelectArea);
                    }
                }
                self.expr(expr);
                self.emit(Inst::SwapArea);
            }
            hir::ExprKind::Send {
                object,
                message,
                args,
            } => {
                self.expr(object);
                let name = message.clone();
                let send = match self.args(args) {
                    Some(argc) => Inst::Send { name, argc },
                    None => Inst::SendList(name),
                };
                self.emit(send);
            }
            hir::ExprKind::AssignSend {
                object,
                message,
                op,
                value,
            } => {
                self.expr(object);
                if let Some(op) = op {
                    self.emit(Inst::Dup);
                    self.emit(Inst::Send {
                        name: message.clone(),
                        argc: 0,
                    });
                    self.expr(value);
                    self.emit(Inst::Binary(*op));
                } else {
                    self.expr(value);
                }
                self.emit(Inst::Send {
                    name: format!("_{message}"),
                    argc: 1,
                });
            }
            hir::ExprKind::IncDecSend {
                object,
                message,
                increment,
                prefix,
            } => {
                self.expr(object);
                self.emit(Inst::Dup);
                self.emit(Inst::Send {
                    name: message.clone(),
                    argc: 0,
                });
                let store = Inst::Send {
                    name: format!("_{message}"),
                    argc: 1,
                };
                self.inc_dec(*increment, store, *prefix);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rharbour_sema::hir::{Expr, ExprKind, Function, FunctionKind, Program, Stmt, StmtKind};

    #[test]
    fn lowered_control_flow_validates() {
        let file = rharbour_source_span();
        let e = |kind| Expr { kind, span: file };
        let s = |kind| Stmt {
            kind,
            span: file,
            line: 1,
        };
        let body = vec![
            s(StmtKind::For {
                var: Var::Local(0),
                start: e(ExprKind::Int(1)),
                end: e(ExprKind::Int(3)),
                step: Some(e(ExprKind::Int(1))),
                body: vec![
                    s(StmtKind::If {
                        branches: vec![(
                            e(ExprKind::Binary {
                                op: BinaryOp::And,
                                left: Box::new(e(ExprKind::Logical(true))),
                                right: Box::new(e(ExprKind::Logical(false))),
                            }),
                            vec![s(StmtKind::Exit)],
                        )],
                        else_branch: vec![s(StmtKind::Loop)],
                    }),
                    s(StmtKind::Expr(e(ExprKind::IncDec {
                        var: Var::Local(0),
                        increment: true,
                        prefix: false,
                    }))),
                ],
            }),
            s(StmtKind::While {
                cond: e(ExprKind::Logical(false)),
                body: vec![s(StmtKind::Exit)],
            }),
            s(StmtKind::Return(Some(e(ExprKind::Var(Var::Local(0)))))),
        ];
        let program = Program {
            statics: Vec::new(),
            functions: vec![Function {
                name: "MAIN".into(),
                kind: FunctionKind::Function,
                is_static: false,
                phase: Phase::Call,
                captures: Vec::new(),
                param_count: 0,
                slots: vec!["I".into()],
                body,
                span: file,
                line: 1,
            }],
            static_count: 0,
            globals: Vec::new(),
            thread_statics: Vec::new(),
            init: None,
        };
        let ir = lower(&program);
        assert_eq!(crate::validate(&ir.functions[0]), Vec::<String>::new());
    }

    fn rharbour_source_span() -> rharbour_source::Span {
        let mut map = rharbour_source::SourceMap::new();
        let id = map.add("t.prg", "");
        rharbour_source::Span::new(id, 0, 0)
    }
}

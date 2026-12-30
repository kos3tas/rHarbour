use crate::*;

/// Checks block references, slot indices and that the operand stack has a
/// consistent depth on every path. Returns one message per problem.
pub fn validate(function: &Function) -> Vec<String> {
    let mut errors = Vec::new();
    let block_count = function.blocks.len();
    let mut depth_at: Vec<Option<u32>> = vec![None; block_count];
    if block_count == 0 {
        return vec![format!("{}: function has no blocks", function.name)];
    }
    depth_at[0] = Some(0);
    let mut work = vec![BlockId(0)];
    while let Some(id) = work.pop() {
        let block = &function.blocks[id.0 as usize];
        let mut depth = depth_at[id.0 as usize].expect("queued blocks have a depth");
        for inst in &block.insts {
            let slots: &[u16] = match inst {
                Inst::Load(Var::Local(slot))
                | Inst::Store(Var::Local(slot))
                | Inst::PushRef(Var::Local(slot)) => std::slice::from_ref(slot),
                Inst::MakeBlock { captures, .. } => captures,
                _ => &[],
            };
            for slot in slots {
                if *slot >= function.slot_count {
                    errors.push(format!(
                        "{}: block {}: slot {slot} out of range",
                        function.name, id.0
                    ));
                }
            }
            let (pop, push) = inst.stack_effect();
            if depth < pop {
                errors.push(format!(
                    "{}: block {}: stack underflow at {inst:?}",
                    function.name, id.0
                ));
                return errors;
            }
            depth = depth - pop + push;
        }
        let (pop, successors) = match &block.term {
            Terminator::Jump(target) => (0, vec![(*target, 0)]),
            Terminator::Branch {
                then_block,
                else_block,
            } => (1, vec![(*then_block, 0), (*else_block, 0)]),
            Terminator::Return => (1, vec![]),
            Terminator::SeqBegin { body, recover, .. } => (0, vec![(*body, 0), (*recover, 1)]),
            Terminator::GuardBegin { body, finally, .. } => (0, vec![(*body, 0), (*finally, 0)]),
        };
        if depth < pop {
            errors.push(format!(
                "{}: block {}: stack underflow at terminator",
                function.name, id.0
            ));
            return errors;
        }
        depth -= pop;
        if matches!(block.term, Terminator::Return) && depth != 0 {
            errors.push(format!(
                "{}: block {}: {depth} values left on return",
                function.name, id.0
            ));
        }
        for (target, extra) in successors {
            let depth = depth + extra;
            let Some(slot) = depth_at.get_mut(target.0 as usize) else {
                errors.push(format!(
                    "{}: block {}: jump to missing block {}",
                    function.name, id.0, target.0
                ));
                continue;
            };
            match *slot {
                None => {
                    *slot = Some(depth);
                    work.push(target);
                }
                Some(existing) if existing != depth => errors.push(format!(
                    "{}: block {}: stack depth {existing} and {depth} meet",
                    function.name, target.0
                )),
                Some(_) => {}
            }
        }
    }
    errors
}

#[cfg(test)]
mod tests {
    use super::*;

    fn function(blocks: Vec<Block>) -> Function {
        Function {
            name: "F".into(),
            is_static: false,
            phase: Phase::Call,
            captures: Vec::new(),
            param_count: 0,
            slot_count: 1,
            line: 1,
            blocks,
        }
    }

    #[test]
    fn accepts_balanced_code() {
        let f = function(vec![Block {
            insts: vec![Inst::PushInt(1)],
            term: Terminator::Return,
        }]);
        assert!(validate(&f).is_empty());
    }

    #[test]
    fn rejects_unbalanced_merge_and_bad_slot() {
        let f = function(vec![
            Block {
                insts: vec![Inst::PushLogical(true)],
                term: Terminator::Branch {
                    then_block: BlockId(1),
                    else_block: BlockId(2),
                },
            },
            Block {
                insts: vec![Inst::PushInt(1)],
                term: Terminator::Jump(BlockId(2)),
            },
            Block {
                insts: vec![Inst::Load(Var::Local(5))],
                term: Terminator::Return,
            },
        ]);
        let errors = validate(&f);
        assert!(errors.iter().any(|e| e.contains("slot 5")), "{errors:?}");
        assert!(errors.iter().any(|e| e.contains("meet")), "{errors:?}");
    }
}

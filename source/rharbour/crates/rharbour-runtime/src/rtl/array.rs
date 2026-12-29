//! Array functions (`source/vm/arrayshb.c`, `source/vm/arrays.c`).

use crate::error::{gen, RtError};
use crate::value::Value;
use crate::{ArrayRef, Builtin, Ctx};

pub(super) const FUNCTIONS: &[(&str, Builtin)] = &[
    ("ARRAY", array),
    ("AADD", aadd),
    ("ASIZE", asize),
    ("ATAIL", atail),
    ("AINS", ains),
    ("ADEL", adel),
    ("HB_ADEL", adel),
    ("AFILL", afill),
    ("ACLONE", aclone),
    ("ACOPY", acopy),
    ("HB_AINS", ains),
    ("ASPLICE", |ctx, args| splice(ctx, args, "ASPLICE")),
    ("AREMOVE", |ctx, args| splice(ctx, args, "AREMOVE")),
    ("AMERGE", amerge),
];

fn array_arg(args: &[Value], index: usize) -> Option<ArrayRef> {
    match args.get(index) {
        Some(Value::Array(a)) => Some(*a),
        _ => None,
    }
}

/// A numeric argument (`ISNUM()`: also a date or a one-character string)
/// as `hb_parnl()` reads it.
fn number_arg(args: &[Value], index: usize) -> Option<i64> {
    args.get(index).and_then(Value::param_num).map(|n| n as i64)
}

/// `hb_parnl()`: 0 when the argument is missing or not numeric.
fn parnl(args: &[Value], index: usize) -> i64 {
    number_arg(args, index).unwrap_or(0)
}

fn new_ragged(ctx: &mut Ctx<'_>, dims: &[i64]) -> Value {
    let len = dims[0] as usize;
    let items = if dims.len() > 1 {
        (0..len).map(|_| new_ragged(ctx, &dims[1..])).collect()
    } else {
        vec![Value::Nil; len]
    };
    ctx.heap.array(items)
}

/// Array( nElements [, nElements...] ): NIL when an argument is not numeric.
fn array(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let mut dims = Vec::with_capacity(args.len());
    for arg in args {
        let Some(n) = arg.param_num() else {
            return Ok(Value::Nil);
        };
        if n < 0.0 {
            return Err(RtError::base(
                gen::BOUND,
                1131,
                "array dimension",
                &args[..1],
            ));
        }
        dims.push(n as i64);
    }
    if dims.is_empty() {
        return Ok(Value::Nil);
    }
    Ok(new_ragged(ctx, &dims))
}

/// AAdd( aArray, xValue ) → xValue.
fn aadd(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(array) = array_arg(args, 0) else {
        return Err(RtError::arg(1123, "AADD", &args[..args.len().min(2)]));
    };
    let value = args.get(1).cloned().unwrap_or(Value::Nil);
    ctx.heap.items_mut(array).push(value.clone());
    Ok(value)
}

/// ASize( aArray, nLength ) → aArray. Wrong arguments: error 2023 (Clipper
/// 5.3a), not substitutable.
fn asize(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    match (array_arg(args, 0), number_arg(args, 1)) {
        (Some(array), Some(len)) => {
            ctx.heap
                .items_mut(array)
                .resize(len.max(0) as usize, Value::Nil);
            Ok(Value::Array(array))
        }
        _ => Err(RtError::base(
            gen::ARG,
            2023,
            "ASIZE",
            &args[..args.len().min(2)],
        )),
    }
}

/// ATail( aArray ): last element, NIL for an empty array or a non-array.
fn atail(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(array_arg(args, 0)
        .and_then(|a| ctx.heap.items(a).last().cloned())
        .unwrap_or(Value::Nil))
}

/// AIns( aArray, nPos [, xValue] [, lExtend] ) → aArray.
fn ains(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(array) = array_arg(args, 0) else {
        return Ok(Value::Nil);
    };
    if matches!(args.get(3), Some(Value::Logical(true))) {
        ctx.heap.items_mut(array).push(Value::Nil);
    }
    if let Some(mut position) = number_arg(args, 1) {
        let items = ctx.heap.items_mut(array);
        let len = items.len() as i64;
        if position < 0 {
            position += len + 1;
        }
        if position > 0 && position <= len {
            items.pop();
            items.insert((position - 1) as usize, Value::Nil);
        }
        if args.len() >= 3 {
            // xHarbour stores the value at the original (unadjusted) position.
            let original = parnl(args, 1);
            if original > 0 && original <= len {
                items[(original - 1) as usize] = args[2].clone();
            }
        }
    }
    Ok(Value::Array(array))
}

/// ADel( aArray [, nPos] [, lShrink] ) → aArray.
fn adel(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(array) = array_arg(args, 0) else {
        return Ok(Value::Nil);
    };
    let items = ctx.heap.items_mut(array);
    let len = items.len() as i64;
    if len > 0 {
        let mut position = number_arg(args, 1).unwrap_or(1);
        if position < 0 {
            position += len + 1;
        }
        if position > 0 && position <= len {
            items.remove((position - 1) as usize);
            if !matches!(args.get(2), Some(Value::Logical(true))) {
                items.push(Value::Nil);
            }
        }
    }
    Ok(Value::Array(array))
}

/// ASplice( aArray, [nPosition], [nCount], [xValue...] ): takes elements
/// out, optionally puts others in their place, and returns the removed ones.
/// Without a position it works on the last element, or behind it when there
/// are values and no count. As in xHarbour the array keeps its length when
/// fewer values come than elements go: NILs are left at the end.
fn splice(ctx: &mut Ctx<'_>, args: &[Value], name: &'static str) -> Result<Value, RtError> {
    let Some(array) = array_arg(args, 0) else {
        return Ok(Value::Nil);
    };
    let len = ctx.heap.len(array);
    if len == 0 {
        return Ok(ctx.heap.array(Vec::new()));
    }
    let values = args.get(3..).unwrap_or(&[]);
    let count = number_arg(args, 2);
    let behind = !values.is_empty() && count.is_none();
    let start = number_arg(args, 1).unwrap_or(len as i64 + i64::from(behind));
    let after_last = start == len as i64 + 1 && !values.is_empty();
    let count = count.unwrap_or(i64::from(!after_last));
    if start < 1 || count < 0 || start > len as i64 && !(after_last && count == 0) {
        return Err(RtError::base(gen::ARG, 1003, name, args));
    }
    let start = start as usize - 1;
    let end = start + (count as usize).min(len - start);
    let items = ctx.heap.items_mut(array);
    let removed: Vec<Value> = items.splice(start..end, values.iter().cloned()).collect();
    if !values.is_empty() && items.len() < len {
        items.resize(len, Value::Nil);
    }
    Ok(ctx.heap.array(removed))
}

/// AMerge( aTarget, aSource, [nPosition] ) → aTarget: the elements of the
/// source inserted, at the end without a position.
fn amerge(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let bad = || RtError::base(gen::ARG, 1003, "AMERGE", args);
    let (Some(target), Some(source)) = (array_arg(args, 0), array_arg(args, 1)) else {
        return Err(bad());
    };
    let added = ctx.heap.items(source).to_vec();
    let len = ctx.heap.len(target);
    let at = number_arg(args, 2).map_or(len as i64, |n| n - 1);
    if at < 0 || at > len as i64 {
        return Err(bad());
    }
    ctx.heap.items_mut(target).splice(at as usize..at as usize, added);
    Ok(args[0].clone())
}

/// AFill( aArray, xValue [, nStart] [, nCount] ) → aArray.
fn afill(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let Some(array) = array_arg(args, 0) else {
        return Err(RtError::base(
            gen::ARG,
            9999,
            "AFILL",
            &args[..args.len().min(4)],
        ));
    };
    let Some(value) = args.get(1) else {
        return Ok(Value::Array(array));
    };
    let len = ctx.heap.len(array) as i64;
    let mut start = parnl(args, 2);
    let mut count = parnl(args, 3);
    if number_arg(args, 3).is_some() && count == 0 {
        return Ok(Value::Array(array));
    }
    if start == 0 {
        start = 1;
    } else if start < 0 {
        return Ok(Value::Array(array));
    }
    if count == 0 {
        count = len;
    } else if count < 0 {
        if start != 1 {
            return Ok(Value::Array(array));
        }
        count = len;
    }
    if start <= len {
        count = count.min(len - start + 1);
        let items = ctx.heap.items_mut(array);
        for item in &mut items[(start - 1) as usize..(start - 1 + count) as usize] {
            *item = value.clone();
        }
    }
    Ok(Value::Array(array))
}

/// AClone( aArray ): deep copy; NIL for a non-array.
fn aclone(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    Ok(match array_arg(args, 0) {
        Some(array) => Value::Array(ctx.heap.clone_array(array)),
        None => Value::Nil,
    })
}

/// ACopy( aSource, aTarget, [nStart], [nCount], [nTargetPos] ) → aTarget
/// (`hb_arrayCopy()` with the 5.3a start rule and without
/// `HB_FIX_ACOPY_BUG`). NIL when either argument is not an array.
fn acopy(ctx: &mut Ctx<'_>, args: &[Value]) -> Result<Value, RtError> {
    let (Some(source), Some(target)) = (array_arg(args, 0), array_arg(args, 1)) else {
        return Ok(Value::Nil);
    };
    // The numbers are unsigned in C: a negative value is huge.
    let unsigned = |index: usize| number_arg(args, index).map(|n| n as u64);
    let src_len = ctx.heap.len(source) as u64;
    let dst_len = ctx.heap.len(target) as u64;
    let start = unsigned(2).filter(|&n| n >= 1).unwrap_or(1);
    let mut position = unsigned(4).filter(|&n| n >= 1).unwrap_or(1);
    if start > src_len || dst_len == 0 {
        return Ok(Value::Array(target));
    }
    let mut count = src_len - start + 1;
    if let Some(n) = unsigned(3) {
        if n <= src_len - start {
            count = n;
        }
    }
    position = position.min(dst_len);
    if count > dst_len - position {
        count = dst_len - position + 1;
    }
    let items: Vec<Value> =
        ctx.heap.items(source)[(start - 1) as usize..(start - 1 + count) as usize].to_vec();
    let dest = ctx.heap.items_mut(target);
    for (offset, item) in items.into_iter().enumerate() {
        dest[(position - 1) as usize + offset] = item;
    }
    Ok(Value::Array(target))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Heap, Settings};

    struct Env {
        heap: Heap,
        settings: Settings,
    }

    impl Env {
        fn new() -> Self {
            Self {
                heap: Heap::new(),
                settings: Settings::default(),
            }
        }

        fn call(&mut self, f: Builtin, args: &[Value]) -> Result<Value, RtError> {
            let mut out = Vec::new();
            f(
                &mut Ctx {
                    settings: &mut self.settings,
                    heap: &mut self.heap,
                    out: &mut out,
                    refs: &[],
                    files: &mut crate::fs::Files::default(),
                    gt: &mut crate::gt::Gt::default(),
                },
                args,
            )
        }

        fn ints(&self, v: &Value) -> Vec<Option<i64>> {
            let Value::Array(a) = v else { panic!("{v:?}") };
            self.heap
                .items(*a)
                .iter()
                .map(|v| match v {
                    Value::Int { value, .. } => Some(*value),
                    _ => None,
                })
                .collect()
        }

        fn arr(&mut self, values: &[i64]) -> Value {
            self.heap
                .array(values.iter().map(|&v| Value::int_const(v)).collect())
        }
    }

    fn n(v: i64) -> Value {
        Value::int_const(v)
    }

    #[test]
    fn array_creates_nested_arrays() {
        let mut env = Env::new();
        let a = env.call(array, &[n(2), n(3)]).unwrap();
        let Value::Array(outer) = a else { panic!() };
        assert_eq!(env.heap.len(outer), 2);
        let Value::Array(inner) = env.heap.items(outer)[1] else {
            panic!()
        };
        assert_eq!(env.heap.items(inner), &[Value::Nil, Value::Nil, Value::Nil]);
        assert_eq!(env.call(array, &[Value::string("xy")]).unwrap(), Value::Nil);
        // A one-character string is numeric (its byte).
        let Value::Array(one) = env.call(array, &[Value::string("\x02")]).unwrap() else {
            panic!()
        };
        assert_eq!(env.heap.len(one), 2);
        assert_eq!(env.call(array, &[n(-1)]).unwrap_err().sub_code, 1131);
    }

    #[test]
    fn acopy_follows_hb_array_copy() {
        let mut env = Env::new();
        let copy = |env: &mut Env, extra: &[Value]| {
            let src = env.arr(&[1, 2, 3, 4]);
            let dst = env.arr(&[0, 0, 0]);
            let mut args = vec![src, dst.clone()];
            args.extend_from_slice(extra);
            assert_eq!(env.call(acopy, &args).unwrap(), dst);
            env.ints(&dst)
        };
        let ints = |v: &[i64]| v.iter().map(|&i| Some(i)).collect::<Vec<_>>();
        assert_eq!(copy(&mut env, &[]), ints(&[1, 2, 3]));
        assert_eq!(copy(&mut env, &[n(2)]), ints(&[2, 3, 4]));
        assert_eq!(copy(&mut env, &[n(1), n(1)]), ints(&[1, 0, 0]));
        assert_eq!(copy(&mut env, &[n(1), n(9), n(3)]), ints(&[0, 0, 1]));
        // Target past the end: the last element (no HB_FIX_ACOPY_BUG).
        assert_eq!(copy(&mut env, &[n(3), n(9), n(9)]), ints(&[0, 0, 3]));
        assert_eq!(copy(&mut env, &[n(5)]), ints(&[0, 0, 0]));
        assert_eq!(env.call(acopy, &[n(1), n(2)]).unwrap(), Value::Nil);
    }

    #[test]
    fn add_size_tail() {
        let mut env = Env::new();
        let a = env.arr(&[1]);
        assert_eq!(env.call(aadd, &[a.clone(), n(2)]).unwrap(), n(2));
        assert_eq!(env.ints(&a), vec![Some(1), Some(2)]);
        assert_eq!(env.call(atail, std::slice::from_ref(&a)).unwrap(), n(2));
        env.call(asize, &[a.clone(), n(3)]).unwrap();
        assert_eq!(env.ints(&a), vec![Some(1), Some(2), None]);
        env.call(asize, &[a.clone(), n(-5)]).unwrap();
        assert_eq!(env.ints(&a), vec![]);
        assert_eq!(env.call(aadd, &[n(1), n(2)]).unwrap_err().sub_code, 1123);
    }

    #[test]
    fn insert_delete_fill() {
        let mut env = Env::new();
        let a = env.arr(&[1, 2, 3]);
        env.call(ains, &[a.clone(), n(2)]).unwrap();
        assert_eq!(env.ints(&a), vec![Some(1), None, Some(2)]);
        env.call(adel, &[a.clone(), n(1)]).unwrap();
        assert_eq!(env.ints(&a), vec![None, Some(2), None]);
        env.call(adel, &[a.clone(), n(-1), Value::Logical(true)])
            .unwrap();
        assert_eq!(env.ints(&a), vec![None, Some(2)]);
        env.call(ains, &[a.clone(), n(1), n(7), Value::Logical(true)])
            .unwrap();
        assert_eq!(env.ints(&a), vec![Some(7), None, Some(2)]);
        env.call(afill, &[a.clone(), n(9), n(2)]).unwrap();
        assert_eq!(env.ints(&a), vec![Some(7), Some(9), Some(9)]);
        env.call(afill, &[a.clone(), n(0), n(1), n(1)]).unwrap();
        assert_eq!(env.ints(&a), vec![Some(0), Some(9), Some(9)]);
    }

    #[test]
    fn clone_is_deep() {
        let mut env = Env::new();
        let inner = env.arr(&[1]);
        let outer = env.heap.array(vec![inner.clone()]);
        let copy = env.call(aclone, std::slice::from_ref(&outer)).unwrap();
        let Value::Array(c) = copy else { panic!() };
        assert_ne!(env.heap.items(c)[0], inner);
    }
}

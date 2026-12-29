//! The table of built-in functions, `functions.txt`.

use std::collections::HashMap;
use std::sync::OnceLock;

#[derive(Debug)]
pub struct Builtin {
    pub name: &'static str,
    /// `Name( parameters )`
    pub signature: &'static str,
    pub params: Vec<&'static str>,
    pub result: &'static str,
    pub description: &'static str,
}

/// All built-in functions in the order of the table.
pub fn all() -> &'static [Builtin] {
    static TABLE: OnceLock<Vec<Builtin>> = OnceLock::new();
    TABLE.get_or_init(|| {
        include_str!("functions.txt")
            .lines()
            .filter(|line| !line.is_empty() && !line.starts_with('#'))
            .filter_map(parse)
            .collect()
    })
}

pub fn find(name: &str) -> Option<&'static Builtin> {
    static INDEX: OnceLock<HashMap<String, usize>> = OnceLock::new();
    let index = INDEX.get_or_init(|| {
        let names = all().iter().enumerate();
        names.map(|(i, f)| (f.name.to_ascii_uppercase(), i)).collect()
    });
    index.get(&name.to_ascii_uppercase()).map(|i| &all()[*i])
}

fn parse(line: &'static str) -> Option<Builtin> {
    let (signature, rest) = line.split_once(" -> ")?;
    let (result, description) = rest.split_once(" | ")?;
    let (name, params) = signature.split_once('(')?;
    let params = params.strip_suffix(')')?.trim();
    Some(Builtin {
        name,
        signature,
        params: match params {
            "" => Vec::new(),
            _ => params.split(',').map(str::trim).collect(),
        },
        result,
        description,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn the_table_has_the_functions_of_the_vm() {
        let lines = include_str!("functions.txt").lines();
        let count = lines.filter(|l| !l.is_empty() && !l.starts_with('#')).count();
        assert_eq!(all().len(), count, "a line of the table is wrong");
        let listed: BTreeSet<String> = all().iter().map(|f| f.name.to_ascii_uppercase()).collect();
        assert_eq!(listed.len(), count, "a function is listed twice");
        let known: BTreeSet<String> = rharbour_vm::function_names().map(str::to_string).collect();
        let missing: Vec<_> = known.difference(&listed).collect();
        let extra: Vec<_> = listed.difference(&known).collect();
        assert!(missing.is_empty() && extra.is_empty(), "missing {missing:?}, extra {extra:?}");
    }
}

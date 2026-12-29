use super::*;
use crate::heap::Heap;
use crate::Settings;

fn call(name: &str, args: &[Value]) -> Value {
    let f = FUNCTIONS
        .iter()
        .flat_map(|t| t.iter())
        .find(|(n, _)| *n == name)
        .map(|(_, f)| *f)
        .unwrap();
    let mut settings = Settings::default();
    let mut out = Vec::new();
    let mut heap = Heap::new();
    f(
        &mut Ctx {
            settings: &mut settings,
            heap: &mut heap,
            out: &mut out,
            refs: &[],
            files: &mut crate::fs::Files::default(),
            gt: &mut crate::gt::Gt::default(),
        },
        args,
    )
    .unwrap()
}

fn hex(value: &Value) -> String {
    match value {
        Value::String(s, _) => s.iter().map(|b| format!("{b:02X}")).collect(),
        other => panic!("{other:?}"),
    }
}

/// Expected results come from the C function of xHarbour
/// (`source/ct/ctcrypt.c`) built alone.
#[test]
fn crypt_matches_ca_tools() {
    let crypt = |data: &str, key: &str| hex(&call("CRYPT", &[Value::string(data), Value::string(key)]));
    assert_eq!(crypt("Hello World", "secret"), "D00AE62FF82C0975E00371");
    assert_eq!(crypt("Warehouse2026", "AB"), "FB54FF1F48BE982F9BDDC12838");
    assert_eq!(crypt("x", "key12345"), "E5");
    assert_eq!(crypt("abc", "k"), "");
    let once = call("CRYPT", &[Value::string("round trip"), Value::string("pw")]);
    let twice = call("CRYPT", &[once, Value::string("pw")]);
    assert_eq!(hex(&twice), hex(&Value::string("round trip")));
}

#[test]
fn seeded_random_numbers_repeat() {
    let mut a = State::default();
    let mut b = State::default();
    seed(&mut a, Some(7));
    seed(&mut b, Some(7));
    for _ in 0..5 {
        let x = random(&mut a);
        assert!((0.0..1.0).contains(&x));
        assert_eq!(x, random(&mut b));
    }
}

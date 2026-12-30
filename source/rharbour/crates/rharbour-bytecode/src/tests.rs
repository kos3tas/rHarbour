use super::*;
use rharbour_diagnostics::Diagnostics;
use rharbour_source::SourceMap;

fn compile(text: &str) -> Module {
    let mut map = SourceMap::new();
    let id = map.add("test.prg", text);
    let mut diags = Diagnostics::new();
    let stream =
        rharbour_pp::preprocess(&mut map, id, &rharbour_pp::Options::default(), &mut diags).stream;
    let ast = rharbour_syntax::parse(&map, &stream, "test", &mut diags);
    let hir = rharbour_sema::analyze(&map, &ast, &mut diags);
    assert!(!diags.has_errors(), "{}", diags.render(&map));
    let program = rharbour_ir::lower(&hir);
    for f in &program.functions {
        assert!(rharbour_ir::validate(f).is_empty());
    }
    generate(&program, "test.prg")
}

const SAMPLE: &str = "PROCEDURE Main()\n   LOCAL i, s := 0\n   FOR i := 1 TO 10 STEP 2\n      IF i % 3 == 0 .AND. i > 1\n         LOOP\n      ENDIF\n      s += i\n   NEXT\n   ? \"sum\", s, 1.5, .T.\n   s := { 1, { 2 } }\n   s[2, 1] += s[1]++\n   RETURN\n";

#[test]
fn generated_code_verifies() {
    let module = compile(SAMPLE);
    verify(&module).unwrap();
    assert_eq!(module.symbols, vec!["QOUT".to_string()]);
    assert_eq!(module.strings, vec![b"sum".to_vec()]);
    assert!(matches!(module.functions[0].code.last(), Some(Op::Return)));
}

/// Sequences, TRY/FINALLY, macros and messages (M5 instructions).
const ERRORS_AND_MACROS: &str = "PROCEDURE Main()\n   LOCAL o, x := \"a\"\n   PRIVATE &x\n   BEGIN SEQUENCE\n      ? &x, &(x)(1), \"t &m\"\n      &x := o:Name\n      o:Name += 1\n   RECOVER USING o\n   END\n   TRY\n      BREAK\n   CATCH o\n   FINALLY\n      ? 1\n   END\n   RETURN\n";

#[test]
fn encode_decode_round_trip() {
    for text in [SAMPLE, ERRORS_AND_MACROS] {
        let module = compile(text);
        verify(&module).unwrap();
        let bytes = encode(&module);
        assert_eq!(&bytes[..4], MAGIC);
        assert_eq!(decode(&bytes).unwrap(), module);
    }
}

#[test]
fn debug_information_survives_encoding() {
    let mut module = compile(SAMPLE);
    let function = |f: &Function| crate::FunctionDebug {
        file: 0,
        slots: vec!["N".to_string(); usize::from(f.slot_count)],
        hidden: false,
    };
    let info = crate::DebugInfo {
        files: vec!["/a/test.prg".into()],
        functions: module.functions.iter().map(function).collect::<Vec<_>>(),
        statics: vec![crate::StaticDebug { name: "S".into(), function: Some("MAIN".into()) }],
        source_codepage: Some("CS852".into()),
    };
    module.debug = Some(Box::new(info.clone()));
    assert_eq!(decode(&encode(&module)).unwrap(), module);
    let mut wrong = info;
    wrong.files.clear();
    module.debug = Some(Box::new(wrong));
    assert_eq!(decode(&encode(&module)), Err(FormatError::BadDebugInfo));
}

#[test]
fn decode_rejects_damaged_files() {
    let bytes = encode(&compile(SAMPLE));
    assert_eq!(decode(b"XXXX"), Err(FormatError::BadMagic));
    assert_eq!(
        decode(&bytes[..bytes.len() - 1]),
        Err(FormatError::Truncated)
    );
    let mut longer = bytes.clone();
    longer.push(0);
    assert_eq!(decode(&longer), Err(FormatError::TrailingBytes));
    let mut version = bytes;
    version[4] = 99;
    assert_eq!(decode(&version), Err(FormatError::UnsupportedVersion(99)));
}

#[test]
fn verifier_rejects_bad_code() {
    let mut module = compile("PROCEDURE Main()\n   ? 1\n   RETURN\n");
    module.functions[0].code.insert(0, Op::Pop);
    assert!(verify(&module).unwrap_err().message.contains("underflow"));
    let mut module = compile("PROCEDURE Main()\n   RETURN\n");
    module.functions[0].code.insert(0, Op::Jump(99));
    assert!(verify(&module)
        .unwrap_err()
        .message
        .contains("out of range"));
    let mut module = compile("PROCEDURE Main()\n   RETURN\n");
    module.functions[0].code = vec![Op::PushNil];
    assert!(verify(&module)
        .unwrap_err()
        .message
        .contains("past the end"));
    module.functions[0].code = vec![Op::PushNil, Op::PushNil, Op::Return];
    assert!(verify(&module)
        .unwrap_err()
        .message
        .contains("left on the stack"));
}

#[test]
fn hrb_modules_have_the_signature_of_harbour() {
    let module = compile(SAMPLE);
    let bytes = encode_hrb(&module);
    assert!(is_hrb(&bytes) && !is_hrb(&encode(&module)));
    assert_eq!(decode_hrb(&bytes).unwrap(), module);
    assert_eq!(decode_hrb(&bytes[..5]), Err(FormatError::Truncated));
    assert_eq!(decode_hrb(b"\xC0HRB\x02\x00rest"), Err(FormatError::OtherCompiler));
    assert_eq!(decode_hrb(b"\xC0HRB\x00\x00rest"), Err(FormatError::BadMagic));
    assert_eq!(decode_hrb(b"text"), Err(FormatError::BadMagic));
}

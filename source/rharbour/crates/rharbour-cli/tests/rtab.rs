//! The table manager rTab (`tools/rtab`) run without a screen: the script
//! `tests/rtab/batch.rts` goes through its commands and the log of the run is
//! compared with `batch.out`. The script ends with a failed check, so the
//! exit status is 1. The exported texts are compared with the files
//! `output.*` next to the script.

use std::path::Path;
use std::process::Command;

const TEXTS: [&str; 5] =
    ["output.html", "output.json", "output.sql", "output_my.sql", "output_ms.sql"];

#[test]
fn script_without_a_screen() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../..");
    let scratch = std::env::temp_dir().join(format!("rharbour-rtab-{}", std::process::id()));
    std::fs::create_dir_all(&scratch).unwrap();
    for name in ["batch.rts", "check.rts", "goods.csv"] {
        std::fs::copy(root.join("tests/rtab").join(name), scratch.join(name)).unwrap();
    }
    let output = Command::new(env!("CARGO_BIN_EXE_rharbour"))
        .arg("run")
        .arg(root.join("tools/rtab/rtab.hbp"))
        .args(["--", "-l", "log.txt", "-b", "batch.rts", "goods.csv", "check.rts"])
        .current_dir(&scratch)
        .output()
        .unwrap();
    // The log is UTF-8 everywhere, the standard output is not on Windows.
    let actual = std::fs::read_to_string(scratch.join("log.txt")).unwrap_or_default();
    let written = |name: &str| std::fs::read(scratch.join(name)).unwrap_or_default();
    let texts = TEXTS.map(|name| (name, String::from_utf8(written(name))));
    let (sheet, print) = (written("output.xlsx"), written("output.pdf"));
    let _ = std::fs::remove_dir_all(&scratch);
    let expected = std::fs::read_to_string(root.join("tests/rtab/batch.out")).unwrap();
    assert_eq!(
        actual.replace("\r\n", "\n"),
        expected.replace("\r\n", "\n"),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(output.status.code(), Some(1));
    for (name, text) in texts {
        let expected = std::fs::read_to_string(root.join("tests/rtab").join(name)).unwrap();
        assert_eq!(
            text.unwrap().replace("\r\n", "\n"),
            expected.replace("\r\n", "\n"),
            "{name}"
        );
    }
    assert!(sheet.starts_with(b"PK\x03\x04"), "output.xlsx");
    assert!(print.starts_with(b"%PDF-"), "output.pdf");
}

//! The generator of the HTML help (`tools/help`). It fails for a function
//! without a description, a command missing in `commands.txt` and a link that
//! leads nowhere.

use std::path::Path;
use std::process::Command;

#[test]
fn help_is_complete() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../..");
    let scratch = std::env::temp_dir().join(format!("rharbour-help-{}", std::process::id()));
    let output = Command::new(env!("CARGO_BIN_EXE_rharbour"))
        .args(["run", "tools/help/help.hbp", "--"])
        .arg(&scratch)
        .current_dir(&root)
        .output()
        .unwrap();
    let page = std::fs::read_to_string(scratch.join("fn-strings.html")).unwrap_or_default();
    let index = std::fs::read_to_string(scratch.join("search-index.js")).unwrap_or_default();
    let _ = std::fs::remove_dir_all(&scratch);
    let text = String::from_utf8_lossy(&output.stdout) + String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{text}");
    assert!(page.contains("<dt id=\"alltrim\"><code><b>AllTrim</b>( cString, [lAnySpace] )"));
    assert!(index.contains("[\"SEEK\",\"command\""));
}

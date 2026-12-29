#!/usr/bin/env python3
"""Generates source/rharbour/crates/rharbour-runtime/src/codepage/data.rs
from the xHarbour code page definitions in references/xharbour/source/codepage.

Usage (from the repository root):
    python3 tools/gen_codepages.py

The generated file holds data only: national alphabets with their sorting
flags and the byte to Unicode tables. The algorithms are rHarbour's own.
"""
import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SRC = ROOT / "references/xharbour/source/codepage"
HDR = ROOT / "references/xharbour/include/hbapicdp.h"
OUT = ROOT / "source/rharbour/crates/rharbour-runtime/src/codepage/data.rs"


def c_string_bytes(text: bytes) -> bytes:
    """Concatenated C string literals → bytes (handles simple escapes)."""
    out = bytearray()
    for lit in re.findall(rb'"((?:[^"\\]|\\.)*)"', text):
        i = 0
        while i < len(lit):
            c = lit[i]
            if c == 0x5C:  # backslash
                n = lit[i + 1]
                if n in b"01234567":
                    m = re.match(rb"[0-7]{1,3}", lit[i + 1:])
                    out.append(int(m.group(0), 8))
                    i += 1 + len(m.group(0))
                    continue
                if n == ord("x"):
                    m = re.match(rb"[0-9a-fA-F]{1,2}", lit[i + 2:])
                    out.append(int(m.group(0), 16))
                    i += 2 + len(m.group(0))
                    continue
                out.append({ord("n"): 10, ord("t"): 9, ord("\\"): 92, ord('"'): 34, ord("'"): 39}[n])
                i += 2
                continue
            out.append(c)
            i += 1
    return bytes(out)


def defines(text: bytes) -> dict:
    return {
        m.group(1).decode(): m.group(2).decode()
        for m in re.finditer(rb"#define\s+(\w+)\s+([^\s/]+)", text)
    }


def value(expr: str, defs: dict) -> int:
    expr = defs.get(expr, expr)
    expr = defs.get(expr, expr)
    return int(expr, 0) if expr not in ("TRUE", "FALSE") else int(expr == "TRUE")


def split_top(body: bytes) -> list:
    """Splits a C initializer at top-level commas outside strings."""
    parts, depth, cur, in_str, i = [], 0, bytearray(), False, 0
    while i < len(body):
        c = body[i]
        if in_str:
            cur.append(c)
            if c == 0x5C:
                cur.append(body[i + 1])
                i += 2
                continue
            if c == 0x22:
                in_str = False
        elif c == 0x22:
            in_str = True
            cur.append(c)
        elif c == ord(",") and depth == 0:
            parts.append(bytes(cur).strip())
            cur = bytearray()
        else:
            if c in b"({":
                depth += 1
            elif c in b")}":
                depth -= 1
            cur.append(c)
        i += 1
    parts.append(bytes(cur).strip())
    return parts


def strip_comments(text: bytes) -> bytes:
    text = re.sub(rb"/\*.*?\*/", b" ", text, flags=re.S)
    return re.sub(rb"//[^\n]*", b" ", text)


def main() -> int:
    header = HDR.read_bytes()
    cpid = {m.group(1).decode(): m.group(2).decode() for m in re.finditer(rb'#define\s+HB_CPID_(\w+)\s+"([^"]+)"', header)}
    unitb = {m.group(1).decode(): m.group(2).decode() for m in re.finditer(rb"#define\s+HB_UNITB_(\w+)\s+&(hb_uniTbl_\w+)", header)}

    tables = {}
    for path in sorted(SRC.glob("uc*.c")):
        text = strip_comments(path.read_bytes())
        codes = re.search(rb"uniCodes\s*\[[^\]]*\]\s*=\s*\{(.*?)\}", text, re.S)
        name = re.search(rb"HB_UNITABLE\s+(hb_uniTbl_\w+)\s*=\s*\{\s*(\w+)", text)
        if not codes or not name:
            print(f"skip {path.name}", file=sys.stderr)
            continue
        values = [int(v, 16) for v in re.findall(rb"0x[0-9A-Fa-f]+", codes.group(1))]
        assert len(values) == 256, path
        tables[name.group(1).decode()] = (cpid.get(name.group(2).decode().replace("HB_CPID_", ""), name.group(2).decode()), values)

    # cp437, the table of the default EN code page, lives in rtl/cdpapi.c.
    cdpapi = strip_comments((ROOT / "references/xharbour/source/rtl/cdpapi.c").read_bytes())
    codes = re.search(rb"s_uniCodes\s*\[[^\]]*\]\s*=\s*\{(.*?)\}", cdpapi, re.S)
    values = [int(v, 16) for v in re.findall(rb"0x[0-9A-Fa-f]+", codes.group(1))]
    assert len(values) == 256
    tables["hb_uniTbl_437"] = (cpid["437"], values)

    # rHarbour correction: xHarbour's uckam.c is a copy of the Mazovia table.
    # Kamenický (KEYBCS2) is cp437 with these characters at 0x80-0xAF.
    kam = list(tables["hb_uniTbl_437"][1])
    kam[0x80:0xB0] = [
        0x010C, 0x00FC, 0x00E9, 0x010F, 0x00E4, 0x010E, 0x0164, 0x010D,
        0x011B, 0x011A, 0x0139, 0x00CD, 0x013E, 0x013A, 0x00C4, 0x00C1,
        0x00C9, 0x017E, 0x017D, 0x00F4, 0x00F6, 0x00D3, 0x016F, 0x00DA,
        0x00FD, 0x00D6, 0x00DC, 0x0160, 0x013D, 0x00DD, 0x0158, 0x0165,
        0x00E1, 0x00ED, 0x00F3, 0x00FA, 0x0148, 0x0147, 0x016E, 0x00D4,
        0x0161, 0x0159, 0x0155, 0x0154, 0x00BC, 0x00A7, 0x00AB, 0x00BB,
    ]
    tables["hb_uniTbl_kamenicky"] = (tables["hb_uniTbl_kamenicky"][0], kam)

    pages = []
    for path in sorted(SRC.glob("cp*.c")):
        if path.name == "cp_tpl.c":
            continue
        raw = path.read_bytes()
        defs = defines(raw)
        text = strip_comments(raw)
        m = re.search(rb"HB_CODEPAGE\s+s_codepage\s*=\s*\{(.*?)\};", text, re.S)
        if not m:
            print(f"skip {path.name}", file=sys.stderr)
            continue
        parts = split_top(m.group(1))
        ident = c_string_bytes(parts[0]).decode()
        uni = parts[2].decode().replace("HB_UNITB_", "")
        table = unitb[uni]
        n_chars = value(parts[3].decode(), defs)
        upper = c_string_bytes(parts[4])
        lower = c_string_bytes(parts[5])
        # rHarbour correction: cpcskam.c marks a space as an accented E
        # (Kamenický has no Ë), which would give spaces the weight of E.
        if b"~ " in upper and b"~ " in lower:
            upper = upper.replace(b"~ ", b"")
            lower = lower.replace(b"~ ", b"")
        latin, acc_eq, acc_il = (value(p.decode(), defs) for p in parts[6:9])
        pages.append((ident, table, n_chars, upper, lower, latin, acc_eq, acc_il, path.name))

    used = sorted({p[1] for p in pages} | set(tables))
    lines = [
        "// @generated by tools/gen_codepages.py from xHarbour",
        "// references/xharbour/source/codepage. Do not edit by hand.",
        "",
        "use super::{PageDef, UniTable};",
        "",
    ]
    for name in used:
        if name not in tables:
            continue
        uid, values = tables[name]
        const = name.replace("hb_uniTbl_", "UNI_").upper()
        body = ", ".join(f"0x{v:04X}" for v in values)
        lines.append(f'pub(super) static {const}: UniTable = UniTable {{ id: "{uid}", codes: [{body}] }};')
    lines.append("")
    lines.append("pub(super) static CHARSETS: &[&UniTable] = &[")
    for name in used:
        if name in tables:
            lines.append(f"    &{name.replace('hb_uniTbl_', 'UNI_').upper()},")
    lines.append("];")
    lines.append("")
    lines.append("pub(super) static PAGES: &[PageDef] = &[")
    for ident, table, n_chars, upper, lower, latin, acc_eq, acc_il, src in pages:
        const = table.replace("hb_uniTbl_", "UNI_").upper()
        lines.append(
            f'    PageDef {{ id: "{ident}", unicode: &{const}, n_chars: {n_chars}, upper: b"{esc(upper)}", lower: b"{esc(lower)}", '
            f"latin: {str(bool(latin)).lower()}, accented_equal: {str(bool(acc_eq)).lower()}, accented_interleaved: {str(bool(acc_il)).lower()} }}, // {src}"
        )
    lines.append("];")
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text("\n".join(lines) + "\n")
    print(f"{len(pages)} code pages, {len(tables)} unicode tables -> {OUT.relative_to(ROOT)}")
    return 0


def esc(data: bytes) -> str:
    return "".join(chr(b) if 32 <= b < 127 and b not in (34, 92) else f"\\x{b:02X}" for b in data)


if __name__ == "__main__":
    sys.exit(main())

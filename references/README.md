# Reference sources

External material for checking compatibility. The contents of the subfolders are **not stored in Git** (see `.gitignore`); only this description is versioned, so that it is clear what we compare with.

## xHarbour

| Item | Value |
| --- | --- |
| Source | https://github.com/xHarbour-org/xharbour |
| Branch | `main` |
| Commit | `13f796cddef7d21c6fea0ba00997ce377b1248a2` |
| Commit date | 2026-12-08 |
| Downloaded | 2026-12-13 |
| Folder | `references/xharbour/` |
| Left out | `xHarbourBuilder/` (IDE and binaries, 216 MB) and `.git/` |
| License | GPL version 2 or later with the Harbour exception (`references/xharbour/COPYING`) |

Important places:

- `doc/` and `doc/en/` – documentation shipped with the sources (text files by area).
- `include/` – standard headers (`std.ch`, `hbclass.ch`, `set.ch`, `error.ch` …).
- `source/rtl/`, `source/vm/`, `source/rdd/`, `source/pp/`, `source/compiler/` – implementation.
- `tests/` – xHarbour `.prg` test programs.

Online language reference 1.1: https://www.hamor.ro/distr_ext/Doc/xHb/xHarbour%20Language%20Reference/

### Updating to a newer version

```text
git clone --depth 1 https://github.com/xHarbour-org/xharbour.git references/xharbour
```

After an update, write the new commit and date in the table above.

## Rules

- `references/` serves for finding out behaviour. Parts based on these sources are listed in [NOTICE.md](../NOTICE.md) and name the original authors in their headers.
- Every statement about xHarbour behaviour in the documentation and tests names its source: a file in `references/xharbour/` (path and line or function) or a page of the language reference, and the commit from the table above.

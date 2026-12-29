# License

rHarbour is under the **GNU General Public License version 2 or (at your option) any later version, with the rHarbour exception for resulting programs**. Harbour and xHarbour use the same model.

| File | Contents |
| --- | --- |
| [LICENSE](../LICENSE) | text of the GPL version 2 |
| [LICENSE-EXCEPTION](../LICENSE-EXCEPTION) | binding wording of the exception, and the Harbour exception for adopted parts |
| [NOTICE.md](../NOTICE.md) | parts taken from Harbour and xHarbour, and their authors |
| [THIRD-PARTY-LICENSES.txt](../THIRD-PARTY-LICENSES.txt) | licenses of the libraries included in `rharbour` and in finished programs |

## What it means

- **Your own programs** created with rHarbour can be distributed under your own license, including a commercial one, and you do not have to provide their sources or the sources of rHarbour. This also applies to an EXE from `rharbour build`, which contains a copy of the runtime.
- **Include** `THIRD-PARTY-LICENSES.txt` **with such a program**. The TLS libraries (`rustls`, `ring` and others) have their own licenses, which only ask you to keep the authors' notices.
- **rHarbour itself**, modified or not, is distributed under the GPL including its source code.

## Why "or later"

Part of the `ring` library is under the Apache License 2.0. That license is compatible with the GPL version 3, not with version 2. The finished `rharbour.exe` is therefore distributed under the GPL version 3, while the rHarbour source code stays under version 2 or later.

## Adopted parts

A file that contains parts of Harbour or xHarbour names the source, the original authors and the license in its header. Every new file of this kind is also listed in `NOTICE.md`. After a change of dependencies in `Cargo.toml`, `THIRD-PARTY-LICENSES.txt` has to be updated.

## Contributions

Contributions to the project are accepted under the same license and exception.

# Code pages

rHarbour is a universal compiler. It supports all code pages of xHarbour and works with UTF-8 by default.

## Three places where the code page matters

1. **Strings at run time are bytes.** `Len()`, `SubStr()`, `Chr()`, `Asc()` and storing to DBF work with bytes as in Clipper and xHarbour. The active code page (`HB_SetCodepage()`) determines `Upper()`/`Lower()` and the order of strings in the comparisons `<`, `>`, `=` (and in NTX/CDX indexes).
2. **Source text is UTF-8 by default.** Sources in another code page (for example CP852 from old DOS applications) are read with the option `--source-codepage`. String literals are converted at compile time to the code page of the program, if one is given with `--codepage`.
3. **The boundary to the outside.** Console output is translated according to `HB_SetDispCP()`/`HB_SetTermCP()`. Further boundaries (keyboard, DBF) come with the corresponding milestones.

## Default state

Without an option the program runs in the code page `EN` as in xHarbour: upper and lower case only for ASCII, comparison by bytes. Strings from a UTF-8 source stay in UTF-8 and are displayed correctly on a UTF-8 terminal. `Len("čáp")` is 5 (bytes) in this mode.

## `--codepage`

```text
rharbour run program.prg --codepage CSKAM
rharbour build program.prg --codepage CS852 -o program.rbc
```

* literals are converted from UTF-8 to the given code page (a character that the code page does not have is replaced with `?` and the compiler prints warning W0001),
* the program starts with `HB_SetCodepage( <ID> )`,
* console output is converted to UTF-8 (an rHarbour rule for today's terminals; the program can change it with `HB_SetDispCP()`).

The code page is stored in the `.rbc`, so it does not have to be given when the bytecode is run.

## `--source-codepage`

```text
rharbour run program.prg --source-codepage CS852
rharbour build program.prg --source-codepage CS852 --codepage CS852C
```

* source files and all `#include` files are read in the given code page (bytes 0x80–0xFF according to its Unicode table; the collation of the page does not matter, `CS852` and `CS852C` read CP852 the same way),
* a file that starts with a UTF-8 BOM is read as UTF-8 even with this option,
* without `--codepage`, literals keep the bytes they had in the file, as in Clipper, xHarbour and Harbour; `Len( "čáp" )` is then 3 and the program chooses the code page itself with `HB_SetCodepage()`,
* with `--codepage`, literals are converted to the code page of the program (a character it does not have is replaced with `?` and warning W0001).

The compiler works with Unicode internally, so error messages and `rharbour pp` show source characters correctly in UTF-8.

## Harbour code pages with Clipper collation

Harbour also has code pages described by complete tables (upper and lower case, character classes and the weight of every byte) that correspond exactly to Clipper's collation modules (`ntxcz852.obj` and others). xHarbour does not have them; rHarbour takes them over for applications that are compiled with Harbour today and have indexes created with these code pages.

| Id | Description |
| --- | --- |
| `CS852C` | Czech CP852 (ntxcz852.obj) |
| `SK852C` | Slovak CP852 (ntxsl852.obj) |
| `HU852C` | Hungarian CP852 (ntxhu852.obj) |
| `FR850C`, `FR850M` | French CP850 (ntxfre.obj, mdxfre.obj) |
| `DE850M`, `ES850M`, `IT850M`, `NL850M`, `SV850M` | CP850 according to the mdx*.obj modules |
| `NL850` | Dutch CP850 (ntxdut.obj) |
| `DK865`, `NO865` | Danish and Norwegian CP865 |
| `EL437` | Greek CP437 (ntxgr437.obj) |

The collation is simple: the first byte with a different weight decides; digraphs (CH) and accents are not treated specially. For `CS852C` the order is `A a Á á Ä ä B b C c Č č D …`, so `"chata" < "cz"`. Without `SET EXACT` a longer first string equals its beginning, as with the other code pages.

Code pages with the same id as in xHarbour (`DE850`, `IT850`, `SV850`, `SVCLIP`) have a different collation in Harbour; rHarbour stays with xHarbour for them (the primary profile).

## Functions

| Function | Description |
| --- | --- |
| `HB_SetCodepage( [cId] )`, `HB_CdpSelect( [cId] )` | sets the code page, returns the previous id; an unknown id does not change it |
| `HB_CdpList()` | array of all ids |
| `HB_Translate( cText, [cIdIn], [cIdOut] )` | conversion between code pages through Unicode |
| `HB_StrToUTF8( cText, [cId] )`, `HB_UTF8ToStr( cUtf8, [cId] )` | conversion to and from UTF-8 |
| `HB_SetDispCP( cTerm, [cHost] )`, `HB_SetTermCP( … )` | translation of console output; `UTF8` as the terminal is an rHarbour extension |
| `Upper()`, `Lower()` | according to the national alphabet of the active code page |

Code pages from xHarbour: BG866, BGISO, BGMIK, BGWIN, CS852, CSISO, CSKAM, CSWIN, DE850, DEISO, DEWIN, EL737, ELWIN, ES850, ES850C, ESISO, ESISOC, ESWIN, ESWINC, ESMWIN, FR850, FRISO, FRWIN, HR437, HR852, HRWIN, HU852, HU852S, HUISO, HUISOS, HUWIN, HUWINS, IT437, IT850, ITISB, ITISO, ITWIN, LTWIN, PL852, PLISO, PLMAZ, PLWIN, PT850, PTISO, RO852, ROISO, ROWIN, RU866, RUISO, RUKOI8, RUWIN, SK852, SKISO, SKKAM, SKWIN, SL437, SL852, SLISO, SLWIN, SRWIN, SV850, SVCLIP, SVISO, SVWIN, TR857, TRWIN, UA1125, UA866, UAKOI8, UA1251 and the default EN. Additionally from Harbour: CS852C, DE850M, DK865, EL437, ES850M, FR850C, FR850M, HU852C, IT850M, NL850, NL850M, NO865, SK852C, SV850M.

## Data and deviations from xHarbour

The tables are generated by `tools/gen_codepages.py` from the sources in `references/xharbour/source/codepage/` (alphabets and collation flags) and from the `uc*.c` tables (conversion to Unicode). Harbour code pages are generated by `tools/gen_codepages_raw.py <harbour>/src/codepage` into `data_raw.rs` (only the data of the arrays `s_flags`, `s_upper`, `s_lower`, `s_sort`; Harbour is not in `references/`, the version is given in the header of the generated file). The algorithms (building the tables, comparison) are our own and the behaviour corresponds to `hb_cdpRegister` and `hb_cdpcmp`.

The generator corrects two errors in xHarbour data (rHarbour rules):

* `uckam.c` is a copy of the Mazovia table in xHarbour. rHarbour uses the real Kamenický (KEYBCS2) table, verified against the CSKAM and SKKAM alphabets.
* `cpcskam.c` lists a space as an accented "E" (Kamenický has no Ë), so a space would get the weight of the letter E. rHarbour leaves this item out.

On the other hand, a peculiarity of `hb_cdpcmp` is preserved: when strings differ only after a common beginning and the digraph (CH) is in only one of them, it is compared with a stale weight, so for example `"cz" < "chata"`. A deviation would break compatibility with indexes created by xHarbour.

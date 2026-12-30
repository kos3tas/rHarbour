# Languages of messages

`hb_langSelect()` chooses the language of the texts that rHarbour itself gives to a program. A program that does not call it stays in English.

```harbour
hb_cdpSelect( "CS852" )
hb_langSelect( "cs" )

? CDoW( Date() ), CMonth( Date() )     // středa prosinec
```

## What follows the language

- the names of days and months: `CDoW()`, `CMonth()`, `hb_CDay()`, `NToCDoW()`, `NToCMonth()`, `DMY()`, `MDY()`; `CToDoW()` and `CToMonth()` read them back,
- the messages of `NationMsg()`: `Ins` and `Invalid date` on the scoreboard, `Range:` of `RANGE`, headings of `REPORT FORM`, the question of `LABEL FORM … SAMPLE`,
- the answers of `IsAffirm()` and `IsNegative()` (`A/N` in Czech),
- the description of an error (`oError:description`) and operations such as `array access`,
- `hb_langErrMsg()` and `hb_langMessage()`.

These stay in English: the words `Error` and `Quit` in the error box, the letters `Y` and `N` of logical values in GET and `Transform()`, and internal errors that end the program.

## The languages

The texts come from Harbour. Some of its translations are not complete; the missing texts are in English.

| ID | Language | ID | Language | ID | Language |
| --- | --- | --- | --- | --- | --- |
| `be` | Belarusian | `fr` | French | `pl` | Polish |
| `bg` | Bulgarian | `gl` | Galician | `pt` | Portuguese |
| `ca` | Catalan | `he` | Hebrew | `pt_BR` | Portuguese, Brazil |
| `cs` | Czech | `hr` | Croatian | `ro` | Romanian |
| `de` | German | `hu` | Hungarian | `ru` | Russian |
| `de_AT` | German, Austria | `id` | Indonesian | `sk` | Slovak |
| `ee` | Estonian | `is` | Icelandic | `sl` | Slovenian |
| `el` | Greek | `it` | Italian | `sr_cyr` | Serbian, Cyrillic |
| `en` | English | `ko` | Korean | `sr_lat` | Serbian, Latin |
| `eo` | Esperanto | `lt` | Lithuanian | `sv` | Swedish |
| `es` | Spanish | `lv` | Latvian | `tr` | Turkish |
| `es_419` | Spanish, Latin America | `nl` | Dutch | `uk` | Ukrainian |
| `eu` | Basque | | | `zh`, `zh_sim` | Chinese, traditional and simplified |

Capital letters do not matter, except for the IDs in the last paragraph of the next section. An ID may have a country: `cs-CZ`, `en_US`. All languages are always there; `REQUEST HB_LANG_CS` is not needed and does no harm. An unknown ID is the error BASE/1303.

## The code page

The texts are in the code page the program has when it calls `hb_langSelect()`, so select the code page first. A letter that the page does not have loses its accent (`červen` in CP850 is `cerven`), or is `?` when it is not a Latin letter.

In the default page `EN` the texts are in UTF-8 like the strings of the source, see [Code pages](code-pages.md).

The second parameter names another page: `hb_langSelect( "cs", "CSWIN" )`.

The IDs of xHarbour and of older versions of Harbour name the page too, whatever page the program runs in: `CS852`, `CSISO`, `CSKAM`, `CSWIN`, `SK852`, `SKWIN`, `DEWIN`, `PL852`, `HU852`, `RU866`, `UAWIN` and others. `DE`, `ES`, `FR`, `IT`, `PT` and other two-letter IDs of xHarbour in capital letters mean CP850, `EL` CP737 and `RO` CP852; in small letters they use the page of the program.

## Functions

| Function | Description |
| --- | --- |
| `hb_langSelect( [cLangID], [cCodepage] )` | selects a language and returns the ID of the previous one, `EN` at the start; the returned ID selects that language again |
| `Set( _SET_LANGUAGE, [cLangID] )` | the same |
| `hb_langName( [cLangID] )` | the name of a language |
| `hb_langErrMsg( nGenCode )` | the description of an error by its code from `error.ch` |
| `hb_langMessage( nMessage, [cLangID] )` | a text by its number from `hblang.ch`; with an ID that names no code page in UTF-8 |

Each [thread](threads.md) has its own language; a new thread starts with that of the thread that started it.

## Differences from Harbour and xHarbour

- `hb_langSelect()` returns `EN`, `CS852` or `cs`, Harbour returns `en` or `cs.CS852`. In Harbour the returned ID does not select the language again when the texts have national letters.
- Harbour gives the texts in CP437 in the default page `EN`.
- The Czech descriptions of the errors 37 to 41 are corrected; in Harbour they are shifted and `Lock required` reads as a failed lock.
- xHarbour has fewer texts translated and ends the program for an unknown ID.
- Chinese and Korean texts are always in UTF-8, also with `ZHB5` and `ZHGB`.
- `hb_langNew()` is missing; use the second parameter of `hb_langSelect()`.

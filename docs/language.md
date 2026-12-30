# Language

An overview of the language that rHarbour compiles. It is the language of CA-Clipper 5 with the extensions of xHarbour and Harbour. Commands for the screen, tables and settings are in the list of commands of the HTML help, functions in its function reference. What is missing is in [What rHarbour supports](support.md).

## Program structure

```foxpro
#include "inkey.ch"

STATIC s_nCount := 0            // visible in this file

PROCEDURE Main( cFile )         // the program starts here
   LOCAL nLines := CountLines( cFile )
   ? cFile, nLines
   RETURN

STATIC FUNCTION CountLines( cFile )   // callable only from this file
   s_nCount++
   RETURN MLCount( hb_MemoRead( cFile ) )
```

- The program starts with the function `Main()`, or without one with the first function of the first file. A file with a statement outside a function starts with an implicit procedure named after the file.
- Upper and lower case do not matter in names and keywords. Keywords can be shortened to four letters (`FUNC`, `RETU`), as in Clipper.
- A statement ends at the end of the line. `;` at the end of the line continues it, `;` inside the line separates statements.
- Comments: `// text`, `&& text`, `/* text */`, `* text` and `NOTE text` at the start of a line.

### Start and end of a program

```foxpro
INIT PROCEDURE OpenLog( cFile )     // runs before Main(), with its parameters
   ? "starting", cFile
   RETURN

EXIT PROCEDURE CloseLog()           // runs after Main(), after QUIT and after an error
   ? "the end"
   RETURN
```

Several of them run in the order in which they are written, file by file. `QUIT` in an `INIT PROCEDURE` leaves out the others and `Main()`; `QUIT` in an `EXIT PROCEDURE` leaves out the remaining ones. A program cannot call them by name. `ANNOUNCE` and `DYNAMIC` are accepted and change nothing.

## Values

| Type | `ValType()` | Literal |
| --- | --- | --- |
| string | `C` | `"text"`, `'text'`, `[text]`; with escapes `e"two\r\nlines"` |
| memo | `M` | the content of a memo field |
| number | `N` | `12`, `-1.5`, `0xFF`, `0b1010` |
| logical | `L` | `.T.`, `.F.` (also `.Y.`, `.N.`) |
| date | `D` | `{^ 2026/12/29 }`, `0d20261229`, `d"2026-12-29"`; `0d0` is an empty date |
| date with time | `T` | `{^ 2026/12/29 14:30:00 }`, `t"2026-12-29 14:30:00"` |
| array | `A` | `{ 1, "two", { 3 } }` |
| hash | `H` | `{ "a" => 1, "b" => 2 }`, empty `{ => }` |
| code block | `B` | `{\| x, y \| x + y }` |
| object | `O` | `Customer():New()` |
| nothing | `U` | `NIL` |

Strings are sequences of bytes, see [Code pages](code-pages.md). The first element of an array has index 1; negative indexes count from the end. A hash keeps the order in which its keys were added, as in Harbour; `hb_HKeepOrder( h, .F. )` sorts it by key, as in xHarbour. Arrays, hashes and objects are assigned by reference; `AClone()` and `HClone()` make copies.

## Variables

| Declaration | Lifetime and visibility |
| --- | --- |
| `LOCAL a, b := 1, c[ 10 ]` | only in the function |
| `STATIC s := 0` | in the function or file, keeps its value |
| `PRIVATE p` | in the function and in those it calls |
| `PUBLIC g` | everywhere until the end of the program |
| `MEMVAR p` | says that `p` is a `PRIVATE` or `PUBLIC` variable |
| `FIELD name IN people` | says that `name` is a field of a table |

`THREAD STATIC` is a `STATIC` that every [thread](threads.md) has for itself.

`LOCAL` and `STATIC` come before the first executable statement of a function. An assignment to an undeclared name creates a `PRIVATE` variable.

The value of a `STATIC` is a constant. It can use the functions `Chr()`, `Int()`, `Upper()`, `Max()`, `hb_SToD()` and others that depend only on their arguments, and a reference `@Name()`.

A type can follow every name: `LOCAL nCount AS NUMERIC := 0`, `FUNCTION f( cName AS CHARACTER )`, `PRIVATE a AS ARRAY OF NUMERIC`, `LOCAL o AS CLASS Customer`. It is a note for the reader, rHarbour does not check it.

Several source files can share a variable without making it `PUBLIC` (xHarbour):

```foxpro
GLOBAL g_cUser := "nobody"          // in one file, before the first function
GLOBAL EXTERNAL g_cUser             // in the others
```

## Operators

| Operators | Meaning |
| --- | --- |
| `:=`, `+=`, `-=`, `*=`, `/=`, `%=`, `^=` | assignment |
| `++`, `--` | adds or subtracts one |
| `+`, `-`, `*`, `/`, `%`, `^` or `**` | arithmetic; `+` and `-` also join strings and count with dates |
| `==` | equal exactly |
| `=` | equal; strings according to `SET EXACT` |
| `!=`, `<>`, `#` | not equal |
| `<`, `<=`, `>`, `>=` | comparison |
| `$`, `IN` | the left string is contained in the right one; the left value is an item of an array or a key of a hash |
| `&`, `\|`, `^^`, `<<`, `>>` | operations on bits: AND, OR, XOR, shifts (xHarbour) |
| `.AND.`, `.OR.`, `.NOT.` or `!` | logic; the right side is evaluated only when it is needed |
| `HAS`, `LIKE` | a string and a regular expression |
| `@x` | passes the variable itself, not its value; also `@a[ 1 ]`, `@o:nVal` and `@&cName` |
| `&x` | macro: the text in `x` is compiled at run time |
| `->` | field of a work area: `people->name`, `( nArea )->( LastRec() )` |
| `:`, `::` | message to an object, `::` is the object itself in a method |

The operators `HAS`, `LIKE` and `IN` need parentheses after `?`: `? ( cText HAS "[0-9]+" )`.

The operator `&` needs a space after it, `&name` is a macro. The bit operators have an unusual order, taken from xHarbour: everything before the operator is its left operand and only the next value is the right one. `a & b = c` is therefore `( a & b ) = c`, but `a = b & c` is `( a = b ) & c`. Parentheses make it clear. The functions `hb_bitAnd()`, `hb_bitOr()`, `hb_bitXor()` and `hb_bitShift()` do the same and work in Harbour too.

## Conditions

```foxpro
IF nStock == 0
   ? "sold out"
ELSEIF nStock < 5
   ? "last pieces"
ELSE
   ? "in stock"
ENDIF

DO CASE
CASE cKind == "I"
   nStock += nQuantity
CASE cKind == "O"
   nStock -= nQuantity
OTHERWISE
   Alert( "Unknown kind" )
ENDCASE

SWITCH nKey
CASE K_ESC
   lEnd := .T.
   EXIT
CASE K_F1
   Help()
   EXIT
DEFAULT
   Edit( nKey )
END

cText := iif( lNew, "new", "changed" )
```

In `SWITCH` the program continues to the next `CASE` unless there is an `EXIT`.

## Loops

```foxpro
FOR i := 1 TO Len( aItems )
   IF Empty( aItems[ i ] )
      LOOP                      // next pass
   ENDIF
   ? aItems[ i ]
NEXT

FOR i := 10 TO 1 STEP -1
   ? i
NEXT

FOR EACH xItem IN aItems        // arrays, strings and hashes
   ? xItem:__enumIndex(), xItem
NEXT

FOR EACH cName, nAge IN aNames, aAges   // two arrays at once, up to the end of the shorter one
   ? cName, nAge
NEXT

FOR EACH xItem IN aItems DESCEND        // from the last one
   ? xItem
NEXT

DO WHILE ! Eof()
   IF FIELD->PRICE > 100
      EXIT                      // leaves the loop
   ENDIF
   SKIP
ENDDO
```

## Functions

```foxpro
FUNCTION Discount( nPrice, nPercent )
   IF nPercent == NIL           // the caller left it out
      nPercent := 10
   ENDIF
   RETURN nPrice * ( 100 - nPercent ) / 100

FUNCTION Largest( ... )
   LOCAL nMax := PValue( 1 ), i
   FOR i := 2 TO PCount()
      nMax := Max( nMax, PValue( i ) )
   NEXT
   RETURN nMax
```

`...` also passes the arguments on. After named parameters it means the others:

```foxpro
PROCEDURE Log( cLevel, ... )
   LOCAL aValues := { ... }         // an array of the other arguments
   QOut( cLevel + ":", ... )        // the same arguments for another function
   ? Len( aValues )
   RETURN
```

Missing arguments are `NIL`, extra ones are allowed. `f( hb_ArrayToParams( a ) )` passes the elements of an array as separate arguments. `@Discount()` is a reference to a function that `Do()` and `hb_ExecFromArray()` can call.

Names of the Clipper functions can be shortened to four or more letters (`Subs()`, `Repl()`), as in Clipper and Harbour. A function of the program with such a name comes first.

## Code blocks and macros

```foxpro
bDouble := {| n | n * 2 }
? Eval( bDouble, 21 )                           // 42

ASort( aNames,,, {| a, b | Upper( a ) < Upper( b ) } )
AEval( aNames, {| c, i | QOut( i, c ) } )

cExpr := "Upper( NAME ) + CITY"
? &cExpr                                        // evaluates the text
bKey := &( "{|| " + cExpr + " }" )              // a block from a text
```

A block can have statements of its own. They start on the line after the parameters, and `}` stands at the start of a line:

```foxpro
bGrade := {| nPoints |
   LOCAL cGrade := "C"
   IF nPoints > 90
      RETURN "A"
   ENDIF
   RETURN cGrade
}
```

A block remembers the local variables of the place where it was created. A macro sees `PRIVATE` and `PUBLIC` variables and fields, not `LOCAL` ones.

## Errors

```foxpro
TRY
   USE orders EXCLUSIVE NEW
CATCH oError
   ? "Cannot open the table:", oError:Description
FINALLY
   SetCursor( 1 )
END

BEGIN SEQUENCE
   IF ! Prepare()
      BREAK "no data"
   ENDIF
   Print()
RECOVER USING xReason
   ? xReason
ALWAYS                          // like FINALLY, may be left out
   CloseAll()
END SEQUENCE
```

More is in [Errors and macros](errors-and-macros.md).

## Classes

```foxpro
#include "hbclass.ch"

CREATE CLASS Account
   VAR Owner
   VAR Balance INIT 0
   METHOD New( cOwner )
   METHOD Pay( nAmount )
ENDCLASS

METHOD New( cOwner ) CLASS Account
   ::Owner := cOwner
   RETURN Self

METHOD Pay( nAmount ) CLASS Account
   ::Balance += nAmount
   RETURN ::Balance

PROCEDURE Main()
   LOCAL oAccount := Account():New( "Alice" )
   oAccount:Pay( 100 )
   ? oAccount:Owner, oAccount:Balance
   RETURN
```

`WITH OBJECT` saves writing the object again and again:

```foxpro
WITH OBJECT Account():New( "Bob" )
   :Pay( 50 )
   ? :Owner, :Balance
END WITH
```

Inheritance, visibility, operators and the rest are in [Classes and objects](classes.md).

## Work with tables

```foxpro
USE goods NEW SHARED ALIAS g
SET ORDER TO TAG name

SEEK "PENCIL"
IF Found() .AND. RLock()
   REPLACE g->price WITH 12.50
   UNLOCK
ENDIF

LOCATE FOR g->stock == 0
COUNT TO nCount FOR g->price > 100
CLOSE g
```

A field is written as `price`, `g->price` or `FIELD->price`. An expression in another work area is `g->( RecNo() )`. More is in [Databases](rdd.md).

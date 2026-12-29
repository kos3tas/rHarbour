// TEXT … ENDTEXT: to the screen, TEXT TO FILE (SET EXTRA), TEXT INTO a
// variable and xHarbour's `text <line>, <end>`; quotes in the lines, a
// variable named text, TEXT in a comment. DosError() after an error.

PROCEDURE Main()
   LOCAL text := 1, c, bOld
   text := text + 1
   ? text
   TEXT
Hello "world" and 'single'
  second line
   ENDTEXT
   TEXT TO FILE out
first
 second
   ENDTEXT
   ? StrTran( MemoRead( "out.prn" ), Chr( 13 ), "" ) == Chr( 10 ) + "first" + Chr( 10 ) + " second"
   TEXT INTO c
a
b
   ENDTEXT
   ? Len( StrTran( c, Chr( 13 ), "" ) ), c == "a" + hb_eol() + "b" + hb_eol()
   text Line, Done
x1
x2
   endtext
   /* TEXT
   not a block */
   ? "after comment"
   bOld := ErrorBlock( {| e | Break( e ) } )
   BEGIN SEQUENCE
      __CopyFile( "no_such_file.txt", "x.txt" )
   END SEQUENCE
   ErrorBlock( bOld )
   ? DosError(), DosError( 0 ), DosError()
RETURN

PROCEDURE Line( c )
   ? "line:", c
RETURN

PROCEDURE Done()
   ? "done"
RETURN

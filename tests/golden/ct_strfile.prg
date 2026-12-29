// StrFile(), FileStr(), CSetSafety(), FileValid() and small functions of
// Clipper Tools; no output depends on the system. CSetSafety() returns a
// logical value (xHarbour: 0 or 1).
PROCEDURE Main()

   FErase( "cts1.txt" )
   P( SetFCreate(), SetFCreate( 2 ), SetFCreate( 0 ), CSetSafety(), CSetSafety( .T. ), CSetSafety( .F. ), CSetSafety() )
   P( StrFile( "hello", "cts1.txt" ), FileStr( "cts1.txt" ), StrFile( "XY", "cts1.txt", .T. ), FileStr( "cts1.txt" ) )
   P( StrFile( "ab", "cts1.txt", .T., 1 ), FileStr( "cts1.txt" ), FileStr( "cts1.txt", 3 ), FileStr( "cts1.txt", 3, 2 ) )
   P( StrFile( "Q", "cts1.txt", .T., 2, .T. ), FileStr( "cts1.txt" ), StrFile( "new", "cts1.txt" ), FileStr( "cts1.txt" ) )
   P( CSetSafety( .T. ), StrFile( "b", "cts1.txt" ), FileStr( "cts1.txt" ), StrFile( "b", "cts1.txt", .T. ), FileStr( "cts1.txt" ), CSetSafety( .F. ) )
   P( StrFile( "a" + Chr( 26 ) + "b", "cts1.txt" ), Len( FileStr( "cts1.txt" ) ), FileStr( "cts1.txt",,, .T. ), FErase( "cts1.txt" ) )
   P( FileStr( "ctsnone.txt" ), StrFile( "a", "ctsnone/x.txt" ), FileScreen( "ctsnone.txt" ) )
   P( FileValid( "abc.txt" ), FileValid( "a*c.txt" ), FileValid( "" ), FileValid( "abc.txta" ), FileValid( "abcdefghi.txt" ), FileValid( "a b.c" ) )
   P( FileValid( "abcdefghi.txta", 9, 4 ), FileValid( "abc",,, .T. ), FileValid( "a b.c",,,, .T. ) )
   P( IsDir( "." ), IsDir( "ctsnone" ), FilesMax() != 0, FErase( TempFile() ), Occurs( "a", "banana" ), Occurs( "aa", "aaaa" ), Occurs( "", "a" ) )
   P( CSetKey( 5 ), CSetCent( .T. ), CSetCent(), CSetRef( .T. ), CSetRef(), CSetRef( .F. ), CSetRef() )
   P( TokenInit( "a,b;c", ",;" ), TokenNum(), TokenNext( "a,b;c" ), TokenNext( "a,b;c" ), TokenAt(), TokenAt( .T. ), TokenAt( .F., 3 ), TokenEnd(), TokenExit() )
   P( TokenNum(), TokenEnd(), TokenAt(), TokenInit(), TokenNext( "abc" ), RestToken( "" ), TokenExit() )
   P( KeyTime( 1, "25:00" ), WaitPeriod(), WaitPeriod( 6000 ), WaitPeriod( 0 ) )
   P( Len( EnvParam() ) > 0, CtInit(), CtExit(), CtCInit(), CtCExit() )

RETURN

/* Writes the values on one line; control and non-ASCII characters as <hex>. */
PROCEDURE P( ... )

   LOCAL i, x, c, n, cLine := ""

   FOR i := 1 TO PCount()
      x := PValue( i )
      IF ValType( x ) == "C"
         c := ""
         FOR n := 1 TO Len( x )
            IF Asc( SubStr( x, n, 1 ) ) >= 32 .AND. Asc( SubStr( x, n, 1 ) ) < 127
               c += SubStr( x, n, 1 )
            ELSE
               c += "<" + NToC( Asc( SubStr( x, n, 1 ) ), 16, 2, "0" ) + ">"
            ENDIF
         NEXT
         c := "[" + c + "]"
      ELSEIF ValType( x ) == "N"
         c := AllTrim( Str( x ) )
      ELSEIF ValType( x ) == "D"
         c := "d" + DToS( x )
      ELSEIF ValType( x ) == "L"
         c := iif( x, ".T.", ".F." )
      ELSEIF ValType( x ) == "A"
         c := "{" + AllTrim( Str( Len( x ) ) ) + "}"
      ELSE
         c := "NIL"
      ENDIF
      cLine += iif( i == 1, "", " " ) + c
   NEXT
   OutStd( cLine )
   OutStd( hb_eol() )

RETURN

// REPORT FORM and LABEL FORM with .frm and .lbl files as RL.EXE writes
// them: groups, subtotals, wrapped columns, PLAIN, SUMMARY, TO FILE,
// labels across with compressed empty lines. Output of xHarbour.

PROCEDURE Main()
   LOCAL i, aN := { "Ann", "Bob", "Cyril", "Dana", "Eva", "Filip" }
   LOCAL aC := { "Brno", "Brno", "Praha", "Praha", "Praha", "Zlin" }

   WriteFrm( "r1", { { "NAME", "Name", 10, 0, .F. }, { "CITY", "City;Town", 8, 0, .F. }, ;
      { "AMOUNT", "Amount", 8, 2, .T. } }, "Sales report;second line", { "CITY", "City" }, ;
      60, 20, 2, 4 )
   WriteFrm( "r2", { { "NAME", "Name", 6, 0, .F. }, { "NOTE", "Note", 10, 0, .F. }, ;
      { "AMOUNT * 2", "Double", 9, 1, .T. } }, "", NIL, 80, 12, 0, 4 )
   WriteLbl( "l1", { "NAME", "CITY", "", "Str(AMOUNT,8,2)" }, 4, 12, 0, 1, 2, 2 )

   dbCreate( "rt", { { "NAME", "C", 10, 0 }, { "CITY", "C", 8, 0 }, ;
      { "AMOUNT", "N", 8, 2 }, { "NOTE", "C", 30, 0 } } )
   USE rt
   FOR i := 1 TO 6
      APPEND BLANK
      REPLACE NAME WITH aN[ i ], CITY WITH aC[ i ], AMOUNT WITH i * 10.5, ;
         NOTE WITH iif( i % 2 == 0, "short", "a longer note that;wraps around" )
   NEXT
   GO TOP
   REPORT FORM r1 PLAIN
   ? "----"
   REPORT FORM r1 PLAIN SUMMARY FOR AMOUNT > 20
   ? "----"
   REPORT FORM r2 TO FILE r2out
   ? "----"
   ? Len( StrTran( MemoRead( "r2out.prn" ), Chr( 13 ), "" ) )
   LABEL FORM l1
   ? "----"
   LABEL FORM l1 FOR RecNo() > 3
   ? "----"
   LABEL FORM l1 NOCONSOLE TO FILE l1out
   ? Len( StrTran( MemoRead( "l1out.prn" ), Chr( 13 ), "" ) )
   CLOSE
RETURN

STATIC FUNCTION W( n )
RETURN Chr( n % 256 ) + Chr( Int( n / 256 ) )

/* A .frm file: expressions, columns { cExp, cHeader, nWidth, nDec, lTotal }
   and the parameters. */
STATIC PROCEDURE WriteFrm( cName, aCols, cHeader, aGroup, nWidth, nLines, nMargin, nOption )
   LOCAL aExpr := {}, cLengths := "", cOffsets := "", cArea := "", cFields, cParams
   LOCAL nHdr, nGrp := 65535, nGrpHdr := 65535, aCol, cFile, e

   nHdr := AddExpr( aExpr, cHeader )
   IF aGroup != NIL
      nGrp := AddExpr( aExpr, aGroup[ 1 ] )
      nGrpHdr := AddExpr( aExpr, aGroup[ 2 ] )
   ENDIF
   cFields := Replicate( Chr( 0 ), 12 )
   FOR EACH aCol IN aCols
      cFields += W( aCol[ 3 ] ) + Replicate( Chr( 0 ), 3 ) + iif( aCol[ 5 ], "Y", "N" ) + ;
         W( aCol[ 4 ] ) + W( AddExpr( aExpr, aCol[ 1 ] ) ) + W( AddExpr( aExpr, aCol[ 2 ] ) )
   NEXT
   FOR EACH e IN aExpr
      cLengths += W( Len( e ) + 1 )
      cOffsets += W( Len( cArea ) )
      cArea += e + Chr( 0 )
   NEXT
   cParams := W( nHdr ) + W( nGrp ) + W( 65535 ) + W( nGrpHdr ) + W( 65535 ) + ;
      W( nWidth ) + W( nLines ) + W( nMargin ) + W( 0 ) + W( Len( aCols ) ) + ;
      "NNN" + Chr( nOption )
   cFile := W( 2 ) + W( Len( cArea ) ) + PadR( cLengths, 110, Chr( 0 ) ) + ;
      PadR( cOffsets, 110, Chr( 0 ) ) + PadR( cArea, 1440, Chr( 0 ) ) + ;
      PadR( cFields, 300, Chr( 0 ) ) + cParams + W( 2 )
   MemoWrit( cName + ".frm", cFile, .F. )
RETURN

STATIC FUNCTION AddExpr( aExpr, cText )
   AAdd( aExpr, cText )
RETURN Len( aExpr ) - 1

STATIC PROCEDURE WriteLbl( cName, aLines, nHeight, nWidth, nMargin, nBetween, nSpaces, nAcross )
   LOCAL cFile := Chr( 2 ) + PadR( "test", 60 ) + W( nHeight ) + W( nWidth ) + W( nMargin ) + ;
      W( nBetween ) + W( nSpaces ) + W( nAcross ), c
   FOR EACH c IN aLines
      cFile += PadR( c, 60 )
   NEXT
   cFile := PadR( cFile, 1033, " " ) + Chr( 2 )
   MemoWrit( cName + ".lbl", cFile, .F. )
RETURN

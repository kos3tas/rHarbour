/*
 * A table with SMT memos (SIx drivers) becomes one with FPT memos.
 * Tool: tools/smt2fpt/smtfpt.prg.
 */

REQUEST DBFCDX

#define BLOCK 32

STATIC s_cSmt, s_cDbf, s_nRecords

#include "../../tools/smt2fpt/smtfpt.prg"

PROCEDURE Main()

   LOCAL cArray, cLong := Replicate( "0123456789", 7000 ), h, cOld, n

   SET DATE GERMAN
   SET CENTURY ON
   Clean()

   ? "all types"
   Start()
   Record( "A", 1, "Hav" + Chr( 0xA1 ) + Chr( 0xFD ) + "ov" + Chr( 13 ) + Chr( 10 ) + "x" )
   Record( "B", 1, cLong )
   Record( "C", 0x2020, NIL )
   Record( "D", 1, "" )
   cArray := Item( 6, W( 9 ) + Item( 0, "" ) + Item( 1, W( 3 ) + Chr( 0x9F ) + "bc" ) + Item( 1, W( 0 ) ) + Item( 2, L2Bin( -5 ) ) + ;
      Item( 3, Chr( 10 ) + Chr( 2 ) + FToC( 12.5 ) ) + Item( 4, L2Bin( SToD( "20261228" ) - SToD( "19000101" ) + 2415021 ) ) + ;
      Item( 4, L2Bin( 0 ) ) + Item( 5, Chr( 1 ) ) + Item( 6, W( 2 ) + Item( 5, Chr( 0 ) ) + Item( 6, W( 0 ) ) ) )
   Record( "E", 6, cArray )
   Record( "F", 2, Item( 2, L2Bin( 123456 ) ) )
   Record( "G", 4, Item( 4, L2Bin( 2461403 ) ) )
   Record( "H", 5, Item( 5, Chr( 1 ) ) )
   cOld := Finish( "smttest" )
   ? SmtIsTable( "smttest.dbf" )
   Result( SmtToFpt( "smttest.dbf", .T. ) )
   ? "unchanged", hb_MemoRead( "smttest.dbf" ) == cOld, File( "smttest.fpt" )
   h := hb_SetCodepage( "CSWIN" )
   Result( SmtToFpt( "smttest.dbf" ) )
   hb_SetCodepage( h )
   ? SmtIsTable( "smttest.dbf" ), hb_MemoRead( "smt_backup/smttest.dbf" ) == cOld, File( "smttest.smt" ), ;
      File( "smt_backup/smttest.smt" )
   USE smttest VIA "DBFCDX" EXCLUSIVE CODEPAGE "CS852"
   hb_SetCodepage( "CSWIN" )
   DO WHILE ! Eof()
      ? FIELD->CODE, Deleted(), ValType( FIELD->NOTE ), ;
         iif( Len( hb_ValToExp( FIELD->NOTE ) ) > 1000, FIELD->NOTE == cLong, ToEn( hb_ValToExp( FIELD->NOTE ) ) )
      dbSkip()
   ENDDO
   /* The new table can be changed. */
   dbGoto( 3 )
   FIELD->NOTE := { 1, "new" }
   dbCommit()
   ? hb_ValToExp( FIELD->NOTE )
   CLOSE
   hb_SetCodepage( "EN" )

   ? "the originals are not replaced by a second one"
   hb_MemoWrit( "smttest.dbf", cOld )
   hb_FCopy( "smt_backup/smttest.smt", "smttest.smt" )
   Result( SmtToFpt( "smttest.dbf" ) )
   ? hb_MemoRead( "smttest.dbf" ) == cOld, File( "smttest.fpt" ), File( "smttest_s2f.dbf" ), File( "smttest_s2f.fpt" )
   Clean()

   ? "damaged memos"
   Start()
   Record( "A", 1, "good" )
   Record( "B", 9, "type" )
   Record( "C", 6, Item( 6, W( 3 ) + Item( 0, "" ) ) )
   Record( "D", 6, Item( 5, Chr( 1 ) ) )
   Record( "E", 1, "last" )
   s_cSmt := Left( s_cSmt, Len( s_cSmt ) - BLOCK )
   cOld := Finish( "smttest" )
   Result( SmtToFpt( "smttest.dbf" ) )
   ? "unchanged", hb_MemoRead( "smttest.dbf" ) == cOld
   Result( SmtToFpt( "smttest.dbf",, .T. ) )
   USE smttest VIA "DBFCDX" EXCLUSIVE
   DO WHILE ! Eof()
      ? FIELD->CODE, hb_ValToExp( FIELD->NOTE )
      dbSkip()
   ENDDO
   CLOSE
   Clean()

   ? "a damaged header: the size of a block comes from the memos"
   FOR n := 1 TO 3
      Start()
      Record( "A", 1, "first" )
      Record( "B", 6, Item( 6, W( 1 ) + Item( 1, W( 40 ) + Replicate( "x", 40 ) ) ) )
      Record( "C", 0x2020, NIL )
      Record( "D", 1, "last" )
      Finish( "smttest" )
      IF n == 3
         /* Bytes behind the last memo: no size fits. */
         s_cSmt += Replicate( "y", 70000 )
      ENDIF
      /* Not a size at all, and a wrong one. */
      hb_MemoWrit( "smttest.smt", Stuff( s_cSmt, 5, 4, iif( n == 2, L2Bin( 128 ), Chr( 0xF9 ) + Chr( 3 ) + Chr( 0x3E ) + Chr( 0x26 ) ) ) )
      h := SmtToFpt( "smttest.dbf" )
      Result( h )
      ? ToEn( h[ "note" ] )
      IF h[ "error" ] == ""
         USE smttest VIA "DBFCDX" EXCLUSIVE
         DO WHILE ! Eof()
            ? FIELD->CODE, hb_ValToExp( FIELD->NOTE )
            dbSkip()
         ENDDO
         CLOSE
      ENDIF
      Clean()
   NEXT

   ? "other faults"
   Start()
   Record( "A", 1, "good" )
   cOld := Finish( "smttest" )
   FErase( "smttest.smt" )
   Result( SmtToFpt( "smttest.dbf" ) )
   hb_MemoWrit( "smttest.smt", s_cSmt )
   hb_MemoWrit( "smttest.dbf", Left( cOld, Len( cOld ) - 5 ) )
   Result( SmtToFpt( "smttest.dbf" ) )
   dbCreate( "smttest.dbf", { { "CODE", "C", 3, 0 } }, "DBFCDX" )
   ? SmtIsTable( "smttest.dbf" )
   Result( SmtToFpt( "smttest.dbf" ) )
   ? Select(), Alias() == ""
   Clean()

   RETURN

STATIC PROCEDURE Result( h )

   ? "error:", StrTran( ToEn( h[ "error" ] ), "\", "/" ), "records:", h[ "records" ], "memos:", h[ "memos" ], "arrays:", h[ "arrays" ]
   AEval( h[ "bad" ], {| c | QOut( "  ", ToEn( c ) ) } )

   RETURN

/* Readable in the output in any code page. */
STATIC FUNCTION ToEn( cText )

   LOCAL cOut := "", n, cChar

   FOR n := 1 TO Len( cText )
      cChar := SubStr( cText, n, 1 )
      cOut += iif( Asc( cChar ) > 127, "<" + hb_NumToHex( Asc( cChar ) ) + ">", cChar )
   NEXT

   RETURN cOut

STATIC FUNCTION W( nValue )

   RETURN Chr( nValue % 256 ) + Chr( Int( nValue / 256 ) )

STATIC FUNCTION Item( nType, cData )

   RETURN Chr( nType ) + cData

STATIC PROCEDURE Start()

   s_cSmt := ""
   s_cDbf := ""
   s_nRecords := 0

   RETURN

STATIC PROCEDURE Record( cCode, nType, cData )

   LOCAL cField := Space( 10 )

   IF cData != NIL
      cField := W( nType ) + L2Bin( Len( cData ) ) + L2Bin( ( 512 + Len( s_cSmt ) ) / BLOCK )
      s_cSmt += cData + Replicate( Chr( 0 ), BLOCK - Len( cData ) % BLOCK )
   ENDIF
   s_nRecords++
   s_cDbf += iif( cCode == "C", "*", " " ) + PadR( cCode, 3 ) + cField

   RETURN

/* Writes both files; returns the bytes of the table. */
STATIC FUNCTION Finish( cName )

   LOCAL cZero := Chr( 0 )

   s_cDbf := Chr( 0xE5 ) + Chr( 126 ) + Chr( 12 ) + Chr( 28 ) + L2Bin( s_nRecords ) + W( 97 ) + W( 14 ) + Replicate( cZero, 20 ) + ;
      PadR( "CODE", 11, cZero ) + "C" + Replicate( cZero, 4 ) + Chr( 3 ) + Replicate( cZero, 15 ) + ;
      PadR( "NOTE", 11, cZero ) + "M" + Replicate( cZero, 4 ) + Chr( 10 ) + Replicate( cZero, 15 ) + Chr( 13 ) + s_cDbf + Chr( 26 )
   s_cSmt := PadR( L2Bin( ( 512 + Len( s_cSmt ) ) / BLOCK ) + L2Bin( BLOCK ) + "SIxSMT", 512, cZero ) + s_cSmt
   hb_MemoWrit( cName + ".dbf", s_cDbf )
   hb_MemoWrit( cName + ".smt", s_cSmt )

   RETURN s_cDbf

STATIC PROCEDURE Clean()

   AEval( Directory( "smttest*.*" ), {| a | FErase( a[ 1 ] ) } )
   AEval( Directory( "smt_backup/*.*" ), {| a | FErase( "smt_backup/" + a[ 1 ] ) } )
   DirRemove( "smt_backup" )

   RETURN

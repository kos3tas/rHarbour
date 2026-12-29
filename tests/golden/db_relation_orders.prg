// Children of a relation with orders, REINDEX, PACK, COPY, REPLACE and an
// index on a field of the child. The expected output is that of xHarbour
// with SET STRICTREAD ON (43).
REQUEST DBFCDX, DBFFPT


PROCEDURE Main()

   LOCAL cRdd

   Set( 43, .T. )
   FOR EACH cRdd IN { "DBFNTX", "DBFCDX" }
      ? "=====", cRdd
      rddSetDefault( cRdd )
      Fill()
      Natural()
      IF ! cRdd == "DBFFPT"
         Orders()
         Rebuild()
      ENDIF
      Move()
   NEXT
   dbCloseAll()

   RETURN

STATIC PROCEDURE Fill()

   LOCAL i

   dbCloseAll()
   dbCreate( "par", { { "ID", "N", 4, 0 }, { "KEY", "C", 3, 0 } } )
   dbCreate( "chi", { { "KEY", "C", 3, 0 }, { "NUM", "N", 5, 0 }, { "GRP", "C", 2, 0 } } )
   USE par NEW EXCLUSIVE
   FOR i := 1 TO 8
      APPEND BLANK
      par->id := i
      par->key := "K" + StrZero( i * 3 % 8, 2 )
   NEXT
   USE chi NEW EXCLUSIVE
   FOR i := 1 TO 10
      APPEND BLANK
      chi->key := "K" + StrZero( i * 7 % 10, 2 )
      chi->num := i * 10
      chi->grp := "G" + Str( i % 3, 1 )
   NEXT

   RETURN

STATIC PROCEDURE Show( cText )

   ? "  " + cText, chi->( RecNo() ), chi->( Bof() ), chi->( Eof() ), chi->( Found() ), chi->key

   RETURN

STATIC PROCEDURE Natural()

   SELECT par
   SET RELATION TO id INTO chi
   GO 3
   Show( "goto" )
   GO 5
   chi->( dbCommit() )
   Show( "commit" )
   GO 6
   ? chi->( dbRLock() ), chi->( RecNo() )
   chi->( dbUnlock() )
   Show( "lock" )
   SKIP -10
   Show( "bof" )
   ? Bof(), RecNo()
   GO BOTTOM
   Show( "bottom" )
   SKIP
   Show( "eof" )
   chi->( dbGoto( 2 ) )
   Show( "moved" )
   chi->( dbSkip( 0 ) )
   Show( "skip 0" )
   SKIP 0
   Show( "parent skip 0" )
   GO 2
   chi->( __dbZap() )
   Show( "zap" )
   GO 1
   Show( "after zap" )
   SET RELATION TO
   Fill()

   RETURN

STATIC PROCEDURE Orders()

   LOCAL i

   ? "-- orders"
   SELECT chi
   INDEX ON chi->key TAG k1 TO chi
   INDEX ON chi->grp + chi->key TAG g1 TO chi2 ADDITIVE
   SET ORDER TO 1
   SELECT par
   SET RELATION TO key INTO chi
   FOR i := 1 TO 8
      GO i
      ? key, chi->( ordKeyNo() ), chi->( ordKeyVal() ), chi->num
   NEXT
   GO 3
   chi->( ordKeyGoto( 4 ) )
   Show( "keygoto" )
   GO 3
   chi->( ordSkipUnique() )
   Show( "unique" )
   GO 5
   chi->( ordSetFocus( 2 ) )
   Show( "focus 2" )
   GO 5
   chi->( ordSetFocus( 1 ) )
   Show( "focus 1" )
   GO 6
   chi->( ordScope( 0, "K03" ) )
   chi->( ordScope( 1, "K06" ) )
   Show( "scope" )
   GO 1
   Show( "in scope" )
   GO 2
   ? chi->( ordKeyCount() )
   Show( "count" )
   chi->( dbGoTop() )
   Show( "top" )
   GO 3
   chi->( dbSetFilter( {|| chi->num > 40 }, "chi->num > 40" ) )
   ? chi->( ordKeyCount() ), chi->( ordKeyNo() )
   Show( "filter" )
   FOR i := 1 TO 8
      GO i
      ?? "", chi->( RecNo() ), chi->( Found() )
   NEXT
   GO 4
   chi->( dbSkip( -1 ) )
   Show( "skip -1" )
   chi->( ordScope( 0, NIL ) )
   chi->( ordScope( 1, NIL ) )
   chi->( dbClearFilter() )
   SET RELATION TO "G" + Str( id % 3, 1 ) INTO chi SCOPED
   chi->( ordSetFocus( 2 ) )
   GO TOP
   DO WHILE ! Eof()
      ? id, chi->( Eof() ), chi->( ordKeyCount() ), chi->( ordKeyNo() )
      chi->( dbGoBottom() )
      ?? "", chi->num
      chi->( dbSkip() )
      ?? "", chi->( Eof() ), chi->( ordScope( 0 ) )
      SKIP
   ENDDO
   GO 2
   chi->( ordSetFocus( 1 ) )
   Show( "other order" )
   ? chi->( ordScope( 0 ) )
   chi->( ordSetFocus( 2 ) )
   GO 3
   ? chi->( dbSeek( "G1" ) ), chi->( dbSeek( "G0K" ) )
   GO 1
   chi->( ordScope( 0, "G0" ) )
   Show( "own scope" )
   ? chi->( ordScope( 0 ) ), chi->( ordScope( 1 ) )
   SET RELATION TO
   ? chi->( ordScope( 0 ) ), chi->( ordScope( 1 ) )

   RETURN

STATIC PROCEDURE Rebuild()

   ? "-- rebuild"
   SELECT chi
   ordSetFocus( "K1" )
   SELECT par
   SET RELATION TO key INTO chi
   GO 4
   SELECT chi
   INDEX ON chi->num TAG n1 TO chi3 ADDITIVE
   Show( "index" )
   par->( dbGoto( 5 ) )
   REINDEX
   Show( "reindex" )
   ordSetFocus( "K1" )
   par->( dbGoto( 6 ) )
   dbDelete()
   Show( "deleted" )
   par->( dbGoto( 2 ) )
   PACK
   Show( "pack" )
   par->( dbSkip( 0 ) )
   Show( "resync" )
   SELECT par
   INDEX ON Str( chi->num, 5 ) TO par1
   GO TOP
   DO WHILE ! Eof()
      ? id, key, chi->num, ordKeyVal()
      SKIP
   ENDDO
   GO TOP
   chi->num := 1
   ? ordKeyVal(), RecNo(), ordKeyNo()
   REINDEX
   GO TOP
   ? id, chi->num
   SEEK Str( 50, 5 )
   ? Found(), id, chi->num
   INDEX ON Str( chi->num, 5 ) TO par2 FOR chi->( Found() )
   GO TOP
   dbEval( {|| QQOut( id ) } )
   INDEX ON chi->grp TO par3 DESCENDING WHILE id < 6
   GO TOP
   dbEval( {|| QQOut( id ) } )
   SET INDEX TO
   chi->( ordListClear() )
   SET RELATION TO

   RETURN

STATIC PROCEDURE Move()

   LOCAL aRec := {}

   ? "-- transfer"
   SELECT par
   SET RELATION TO id INTO chi
   GO 2
   COPY TO out1 FOR chi->grp == "G1"
   ? RecNo(), chi->( RecNo() )
   USE out1 NEW
   dbEval( {|| QQOut( field->id ) } )
   USE
   SELECT par
   GO TOP
   SORT TO out2 ON key FOR chi->num > 20
   ? RecNo(), Eof(), chi->( RecNo() )
   USE out2 NEW
   dbEval( {|| QQOut( field->id ) } )
   USE
   SELECT par
   TOTAL ON .T. TO out3 FIELDS id FOR chi->num < 60
   USE out3 NEW
   ? id, LastRec()
   USE
   SELECT par
   LOCATE FOR chi->num = 40
   ? Found(), RecNo()
   CONTINUE
   ? Found(), RecNo()
   GO 3
   REPLACE id WITH 9, chi->num WITH 77
   ? id, chi->num, chi->( RecNo() )
   SKIP 0
   ? id, chi->num, chi->( RecNo() )
   REPLACE ( "chi" )->num WITH 78, field->id WITH 8
   ? id, chi->num, chi->( RecNo() )
   REPLACE ALL id WITH chi->num
   GO TOP
   dbEval( {|| QQOut( id ) } )
   SUM id TO aRec
   ? aRec
   GO 4
   DELETE
   ? Deleted(), chi->( Deleted() )
   PACK
   ? RecNo(), chi->( RecNo() )
   ZAP
   ? RecNo(), chi->( RecNo() ), chi->( Eof() )
   APPEND BLANK
   ? chi->( RecNo() )
   chi->( dbGoto( 2 ) )
   APPEND BLANK
   ? chi->( RecNo() )
   SET RELATION TO
   SELECT chi
   SET RELATION TO 1 INTO par
   GO 3
   CLOSE par
   ? dbRelation() == "", LastRec()

   RETURN

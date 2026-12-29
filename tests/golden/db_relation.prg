// SET RELATION: when children move, chains, SCOPED, closing, errors.
// The expected output is the output of xHarbour.
#include "dbinfo.ch"
REQUEST DBFCDX, DBFFPT
PROCEDURE Main()

   LOCAL cRdd
   FOR EACH cRdd IN { "DBFNTX", "DBFCDX" }
      ? "=====", cRdd
      rddSetDefault( cRdd )
      Fill()
      Basic()
      Chain()
      Multi()
      Scoped()
      Closing()
      Mixed()
      Bad()
   NEXT
   dbCloseAll()

   RETURN

FUNCTION Ev( cName, xValue )

   Evals( Evals() + cName + " " )

   RETURN xValue

FUNCTION Evals( cNew )

   STATIC s_cLog := ""

   IF cNew != NIL
      s_cLog := cNew
   ENDIF

   RETURN s_cLog

STATIC PROCEDURE ShowLog()

   ? "  eval:", Evals()
   Evals( "" )

   RETURN

STATIC PROCEDURE Fill()

   LOCAL i
   dbCreate( "ord", { { "ID", "N", 4, 0 }, { "CUST", "C", 3, 0 }, { "REC", "N", 4, 0 } } )
   dbCreate( "cus", { { "CODE", "C", 3, 0 }, { "NAME", "C", 10, 0 }, { "CITY", "N", 3, 0 } } )
   dbCreate( "itm", { { "ORDID", "N", 4, 0 }, { "TXT", "C", 6, 0 } } )
   dbCreate( "cit", { { "NAME", "C", 10, 0 } } )
   USE cus NEW EXCLUSIVE
   FOR i := 1 TO 5
      APPEND BLANK
      REPLACE code WITH "C" + StrZero( 6 - i, 2 ), name WITH "Name" + StrZero( 6 - i, 2 ), city WITH i
   NEXT
   INDEX ON code TO cus
   USE ord NEW EXCLUSIVE
   FOR i := 1 TO 6
      APPEND BLANK
      REPLACE id WITH i, cust WITH "C" + StrZero( i, 2 ), rec WITH 7 - i
   NEXT
   USE cit NEW EXCLUSIVE
   FOR i := 1 TO 4
      APPEND BLANK
      REPLACE name WITH "City" + StrZero( i, 2 )
   NEXT
   USE itm NEW EXCLUSIVE
   FOR i := 1 TO 12
      APPEND BLANK
      REPLACE ordid WITH i % 4 + 1, txt WITH "it" + StrZero( i, 2 )
   NEXT
   INDEX ON ordid TO itm
   dbCloseAll()

   RETURN

STATIC PROCEDURE Open()

   dbCloseAll()
   Evals( "" )
   USE ord NEW EXCLUSIVE
   USE cus NEW EXCLUSIVE
   SET INDEX TO cus
   USE itm NEW EXCLUSIVE
   SET INDEX TO itm
   USE cit NEW EXCLUSIVE
   SELECT ord

   RETURN

STATIC PROCEDURE Show( cAlias )

   ? "  " + cAlias, ( cAlias )->( RecNo() ), ( cAlias )->( Bof() ), ( cAlias )->( Eof() ), ( cAlias )->( Found() )

   RETURN

STATIC PROCEDURE Basic()

   ? "-- basic"
   Open()
   ? dbRelation(), dbRSelect( 1 ), DbInfo( DBI_CHILDCOUNT )
   SET RELATION TO Ev( "cust", ord->cust ) INTO cus
   ShowLog()
   ? "[" + dbRelation() + "]", dbRelation( 1 ), "[" + dbRelation( 2 ) + "]"
   ? dbRSelect(), dbRSelect( 0 ), dbRSelect( 1 ), dbRSelect( 2 ), DbInfo( DBI_CHILDCOUNT )
   ? DbInfo( DBI_SCOPEDRELATION, 1 ), DbInfo( DBI_SCOPEDRELATION, 0 ), DbInfo( DBI_SCOPEDRELATION, 5 )
   Show( "cus" )
   ShowLog()
   GO TOP
   ShowLog()
   DO WHILE ! Eof()
      ? id, cust, cus->code, cus->name, cus->( Found() ), cus->( RecNo() )
      ShowLog()
      SKIP
   ENDDO
   Show( "cus" )
   ShowLog()
   GO 2
   SKIP
   SKIP
   ShowLog()
   ? cus->name
   ShowLog()
   cus->( dbGoto( 5 ) )
   ? cus->name
   GO 3
   cus->( dbGoto( 5 ) )
   ShowLog()
   GO 3
   cus->( dbSkip() )
   ShowLog()
   Show( "cus" )
   GO 4
   cus->( dbGoTop() )
   Show( "cus" )
   ShowLog()
   GO 4
   cus->( dbGoBottom() )
   Show( "cus" )
   ShowLog()
   GO 4
   cus->( dbSeek( "C01" ) )
   Show( "cus" )
   ShowLog()
   GO 4
   ? cus->( dbSeek( "XXX" ) )
   Show( "cus" )
   ShowLog()
   GO 4
   cus->( dbSeek( "C025", .T. ) )
   Show( "cus" )
   ShowLog()
   GO 4
   ? cus->( Deleted() )
   ShowLog()
   GO 5
   ? cus->( LastRec() ), cus->( FieldGet( 1 ) )
   ShowLog()
   GO 2
   cus->name := "NEW"
   ShowLog()
   GO 3
   ? cus->( ordKeyNo() ), cus->( ordKeyVal() ), cus->( ordKeyCount() )
   ShowLog()
   GO 1
   cus->( ordSetFocus( 0 ) )
   ? cus->( RecNo() )
   ShowLog()
   cus->( ordSetFocus( 1 ) )
   GO 1
   cus->( dbAppend() )
   cus->code := "C00"
   Show( "cus" )
   ShowLog()
   GO 1
   cus->( dbDelete() )
   ShowLog()
   GO 2
   GO 1
   ? cus->( Deleted() ), cus->code
   cus->( dbRecall() )
   ? dbRelation()
   SET RELATION TO
   ? "[" + dbRelation() + "]", dbRSelect( 1 )
   ShowLog()
   GO 3
   Show( "cus" )
   APPEND BLANK
   SET RELATION TO cust INTO cus
   GO 1
   ? cus->code
   APPEND BLANK
   ? cus->code
   ord->cust := "C04"
   ? cus->code
   GO RecNo()
   ? cus->code
   ord->cust := "C02"
   SKIP 0
   ? cus->code
   SET SOFTSEEK ON
   ord->cust := "C029"
   SKIP 0
   Show( "cus" )
   ord->cust := "C0"
   SKIP 0
   Show( "cus" )
   SET SOFTSEEK OFF
   GO TOP
   SKIP -1
   Show( "cus" )

   RETURN

STATIC PROCEDURE Chain()

   ? "-- chain"
   Open()
   cus->( dbSetRelation( "cit", {|| Ev( "city", cus->city ) }, "city" ) )
   ? cus->( dbRelation() ), cus->( dbRSelect( 1 ) )
   SET RELATION TO Ev( "cust", cust ) INTO cus
   GO TOP
   ShowLog()
   DO WHILE ! Eof()
      ? id, cit->name, cit->( RecNo() ), cit->( Eof() ), cus->name
      ShowLog()
      SKIP
   ENDDO
   Show( "cit" )
   Show( "cus" )
   GO 2
   cus->( dbSkip() )
   ShowLog()
   ? cit->name
   ShowLog()
   SELECT cus
   SET FILTER TO cit->name > "City02"
   GO TOP
   DO WHILE ! Eof()
      ? code, cit->name
      SKIP
   ENDDO
   ShowLog()
   SELECT ord
   GO TOP
   Show( "cus" )
   GO 4
   Show( "cus" )
   GO 3
   Show( "cus" )
   Show( "cit" )
   cus->( dbClearFilter() )
   GO TOP
   cus->( dbClearRelation() )
   ShowLog()
   GO 3
   Show( "cus" )
   Show( "cit" )

   RETURN

STATIC PROCEDURE Multi()

   LOCAL n := 1

   ? "-- multi"
   Open()
   SET RELATION TO cust INTO cus, TO rec INTO cit
   SET RELATION ADDITIVE TO id INTO itm
   ? DbInfo( DBI_CHILDCOUNT ), dbRelation( 1 ), dbRelation( 2 ), dbRelation( 3 ), dbRSelect( 1 ), dbRSelect( 2 ), dbRSelect( 3 )
   GO TOP
   DO WHILE ! Eof()
      ? id, cus->name, cit->name, cit->( Eof() ), itm->txt, itm->( Found() )
      SKIP
   ENDDO
   LOCATE FOR cus->name = "Name03"
   ? Found(), RecNo()
   COUNT FOR itm->( Eof() ) TO n
   ? n, RecNo()
   SET FILTER TO cit->name = "City0" .AND. cus->code <= "C04"
   GO TOP
   ? RecNo()
   dbEval( {|| QOut( id, cit->name ) } )
   ? cit->( RecNo() )
   SET FILTER TO
   SET RELATION TO rec + 1 INTO cit
   ? DbInfo( DBI_CHILDCOUNT ), dbRelation()
   GO 5
   ? cus->( RecNo() ), cit->( RecNo() ), itm->( RecNo() )
   SET RELATION ADDITIVE TO 2 INTO cit
   GO 6
   ? cit->( RecNo() ), DbInfo( DBI_CHILDCOUNT )
   dbClearRel()
   ? DbInfo( DBI_CHILDCOUNT )

   RETURN

STATIC PROCEDURE Items()

   itm->( dbEval( {|| QQOut( " ", RTrim( itm->txt ) ) } ) )

   RETURN

STATIC PROCEDURE Scoped()

   ? "-- scoped"
   Open()
   SET RELATION TO Ev( "id", id ) INTO itm SCOPED
   ? dbRelation(), DbInfo( DBI_SCOPEDRELATION, 1 )
   GO TOP
   ShowLog()
   DO WHILE ! Eof()
      ? id, itm->( Found() ), itm->( Eof() )
      Items()
      Show( "itm" )
      SKIP
   ENDDO
   ShowLog()
   GO 2
   itm->( dbGoBottom() )
   ShowLog()
   Show( "itm" )
   GO 3
   itm->( dbGoTop() )
   Show( "itm" )
   itm->( dbSkip( -1 ) )
   Show( "itm" )
   GO 1
   ? itm->( ordScope( 0 ) ), itm->( ordScope( 1 ) )
   ? itm->( ordKeyCount() ), itm->( dbSeek( 3 ) ), itm->( dbSeek( 1 ) )
   ShowLog()
   GO 4
   itm->( dbGoto( 1 ) )
   ShowLog()
   Show( "itm" )
   ? itm->( ordScope( 0 ) )
   GO 2
   SET RELATION TO
   ShowLog()
   ? itm->( ordScope( 0 ) ), itm->( ordScope( 1 ) )
   Show( "itm" )
   itm->( dbGoTop() )
   Show( "itm" )
   ordSetRelation( "itm", {|| ord->id }, "id" )
   GO 3
   Items()
   ? DbInfo( DBI_SCOPEDRELATION, 1 )

   RETURN

STATIC PROCEDURE Closing()

   ? "-- closing"
   Open()
   SET RELATION TO Ev( "cust", cust ) INTO cus, Ev( "id", id ) INTO itm SCOPED
   GO 3
   ShowLog()
   CLOSE cus
   ShowLog()
   ? DbInfo( DBI_CHILDCOUNT ), dbRelation()
   GO 2
   USE
   ShowLog()
   SELECT itm
   Show( "itm" )
   ? itm->( ordScope( 0 ) )
   Open()
   SET RELATION TO Ev( "cust", cust ) INTO cus
   cus->( dbSetRelation( "cit", {|| Ev( "city", cus->city ) }, "city" ) )
   GO 2
   dbCloseAll()
   ShowLog()
   ? Select()
   SELECT 3
   USE ord
   SELECT 2
   USE cus
   SET INDEX TO cus
   ord->( dbSetRelation( 2, {|| Ev( "cust", ord->cust ) }, "cust" ) )
   ord->( dbGoto( 2 ) )
   ? cus->name
   USE itm
   ? ord->( DbInfo( DBI_CHILDCOUNT ) )
   ord->( dbGoto( 1 ) )
   ShowLog()

   RETURN

STATIC PROCEDURE Mixed()

   ? "-- values"
   Open()
   dbSetRelation( "cus", {|| Ev( "x", 5 ) } )
   ? dbRelation()
   GO 3
   Show( "cus" )
   dbClearRelation()
   dbSetRelation( "cit", {|| "abc" }, "abc" )
   GO 3
   Show( "cit" )
   dbClearRelation()
   dbSetRelation( "cit", {|| NIL } )
   GO 3
   Show( "cit" )
   dbClearRelation()
   dbSetRelation( "cit", {|| -3 } )
   GO 3
   Show( "cit" )
   dbClearRelation()
   dbSetRelation( "cit", {|| 2.9 } )
   GO 3
   Show( "cit" )
   cit->( dbGoto( 1 ) )
   dbClearRelation()
   Show( "cit" )
   itm->( dbSetRelation( "cus", {|| "C" + StrZero( itm->ordid, 2 ) } ) )
   SELECT itm
   INDEX ON cus->name + txt TO itm2
   GO TOP
   DO WHILE ! Eof()
      ?? " ", RTrim( txt ), RTrim( cus->name )
      SKIP
   ENDDO
   GO 1
   itm->ordid := 1
   ? ordKeyVal()
   GO TOP
   ? txt, cus->name
   GO 2
   SELECT cus
   SKIP
   ? RecNo()
   SELECT ord
   SET RELATION TO cust INTO cus
   GO 3
   cus->( dbSetFilter( {|| cus->code < "C03" }, "" ) )
   ? cus->code
   GO 4
   ? cus->code, cus->( Eof() ), cus->( Found() )
   SET DELETED ON
   GO 1
   cus->( dbDelete() )
   GO 2
   GO 1
   ? cus->code, cus->( Eof() ), cus->( Found() )
   SET DELETED OFF
   cus->( dbRecall() )

   RETURN

STATIC PROCEDURE Try( cName, bBlock )

   LOCAL oErr, bOld := ErrorBlock( {| e | Break( e ) } )

   BEGIN SEQUENCE
      ? cName, Eval( bBlock )
   RECOVER USING oErr
      ? cName, "error", oErr:SubSystem, oErr:SubCode, oErr:GenCode, oErr:Operation, oErr:Description, ValType( oErr:Args ), oErr:CanRetry, oErr:CanDefault, oErr:CanSubstitute
   END SEQUENCE
   ErrorBlock( bOld )

   RETURN

STATIC PROCEDURE Bad()

   ? "-- errors"
   Open()
   Try( "none", {|| dbSetRelation() } )
   Try( "one", {|| dbSetRelation( "cus" ) } )
   Try( "nil", {|| dbSetRelation( NIL, {|| 1 } ) } )
   Try( "log", {|| dbSetRelation( .T., {|| 1 } ) } )
   Try( "scoped", {|| dbSetRelation( "cus", {|| 1 }, "", 1 ) } )
   Try( "alias", {|| dbSetRelation( "nope", {|| 1 } ) } )
   ? Alias()
   Try( "number", {|| dbSetRelation( 20, {|| 1 } ) } )
   Try( "zero", {|| dbSetRelation( 0, {|| 1 } ) } )
   Try( "letter", {|| dbSetRelation( "B", {|| "C01" } ) } )
   ? dbRSelect( 1 )
   Try( "expr", {|| dbClearRelation(), dbSetRelation( "cit", {|| ord->nofield } ), dbGoto( 2 ) } )
   Try( "read", {|| cit->( RecNo() ) } )
   Try( "again", {|| cit->( RecNo() ) } )
   ? Alias()
   dbCloseAll()
   Try( "notable", {|| dbSetRelation( "cus", {|| 1 } ) } )
   Try( "clear", {|| dbClearRelation() } )
   Try( "rel", {|| dbRelation() } )
   Try( "sel", {|| dbRSelect( 1 ) } )

   RETURN

// rharbour-test: args --gt dump
// DbEdit(): user function by name (modes, column, typed-ahead keys, DE_REFRESH after a
// delete), columns as expressions, blocks and { block, colour block }, pictures,
// headings, footings, separators, Ctrl+Down moving a column.
// Snapshots of the screen (text and colour attributes) go to stdout;
// the output is that of real xHarbour (GTSTD).
#include "tbsnap.ch"
#include "inkey.ch"
#include "dbedit.ch"

PROCEDURE Main()
   LOCAL n
   SET DATE TO ANSI
   SnapOpen()
   dbCreate( "de1data", { { "NAME", "C", 10, 0 }, { "QTY", "N", 6, 2 }, { "DT", "D", 8, 0 }, { "OK", "L", 1, 0 } } )
   USE de1data NEW EXCLUSIVE
   FOR n := 1 TO 12
      dbAppend()
      FIELD->NAME := "Rec" + LTrim( Str( n ) )
      FIELD->QTY := n * 2.5
      FIELD->DT := SToD( "20240101" ) + n
      FIELD->OK := n % 2 == 0
   NEXT
   dbGoTop()
   SetColor( "W/N,N/W,GR+/N,B/W,R/N" )
   CLS
   SetKey( Asc( "~" ), {|| Snap( "setkey", 0, 14 ) } )
   // typed ahead: handled before DE_INIT
   KEYBOARD Chr( K_DOWN ) + Chr( K_DOWN )
   ? DbEdit( 1, 1, 12, 70, { "NAME", "QTY * 2", {|| DToS( FIELD->DT ) }, { "OK", {| x | iif( x, { 3, 4 }, { 1, 2 } ) } } }, ;
      "MyUdf", { NIL, "@E 999.99" }, { "Name;first", "Twice" }, Chr( 205 ), { " | ", " : ", " ! ", " | " }, "-", { "f1", "f2;two", "", "f4" } )
   Snap( "after 1", 0, 14 )
   ? RecNo(), Row(), Col()
   SetKey( Asc( "~" ), NIL )
   SnapClose()
   RETURN

FUNCTION MyUdf( nMode, nCol, oB )
   STATIC s_nCalls := 0
   LOCAL nKey := LastKey()
   s_nCalls++
   Snap( "udf " + LTrim( Str( s_nCalls ) ) + " mode " + LTrim( Str( nMode ) ) + " col " + LTrim( Str( nCol ) ) + ;
      " rec " + LTrim( Str( RecNo() ) ) + " key " + LTrim( Str( nKey ) ) + " obj " + ValType( oB ), 0, 14 )
   DO CASE
   CASE nMode == DE_INIT
      KEYBOARD Chr( K_DOWN ) + Chr( K_RIGHT ) + Chr( K_PGDN ) + "~" + Chr( K_CTRL_PGUP ) + ;
         Chr( K_UP ) + Chr( K_CTRL_DOWN ) + "x" + "d" + Chr( K_CTRL_PGDN ) + Chr( K_DOWN ) + ;
         Chr( K_END ) + Chr( K_HOME ) + "q"
   CASE nMode == DE_EXCEPT .AND. nKey == Asc( "d" )
      dbDelete()
      dbSkip()
      RETURN DE_CONT
   CASE nMode == DE_EXCEPT .AND. nKey == Asc( "x" )
      RETURN 99
   CASE nMode == DE_EXCEPT .AND. nKey == Asc( "q" )
      RETURN DE_ABORT
   ENDCASE
   RETURN DE_CONT

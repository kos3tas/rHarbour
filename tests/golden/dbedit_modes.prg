// rharbour-test: args --gt dump
// DbEdit(): without a user function (Enter and Esc end it), display only (.F.),
// argument errors, no work area, an empty table (DE_EMPTY), DE_APPEND mode,
// a user function as a block, the record moved by the user function.
// Snapshots of the screen (text and colour attributes) go to stdout;
// the output is that of real xHarbour (GTSTD).
#include "tbsnap.ch"
#include "inkey.ch"
#include "dbedit.ch"

PROCEDURE Main()
   LOCAL n, oErr, nStep := 0
   SET DATE TO ANSI
   SnapOpen()
   SetColor( "W/N,N/W,GR+/N,B/W,R/N" )
   CLS
   // no work area
   ErrorBlock( {| e | Break( e ) } ) ; BEGIN SEQUENCE
      DbEdit()
   RECOVER USING oErr
      Snap( "no area " + oErr:SubSystem + " " + LTrim( Str( oErr:SubCode ) ) + " " + oErr:Operation + " / " + oErr:Description, 0, 0 )
   END

   dbCreate( "de2data", { { "NAME", "C", 8, 0 }, { "NUM", "N", 4, 0 } } )
   USE de2data NEW EXCLUSIVE
   FOR n := 1 TO 5
      dbAppend()
      FIELD->NAME := "Item" + LTrim( Str( n ) )
      FIELD->NUM := n * 11
   NEXT
   dbGoTop()

   ErrorBlock( {| e | Break( e ) } ) ; BEGIN SEQUENCE
      DbEdit( "1" )
   RECOVER USING oErr
      Snap( "bad arg " + oErr:SubSystem + " " + LTrim( Str( oErr:SubCode ) ) + " " + oErr:Operation + " / " + oErr:Description, 0, 0 )
   END
   ErrorBlock( {| e | Break( e ) } ) ; BEGIN SEQUENCE
      DbEdit( 1, 1, 8, 40, , 5 )
   RECOVER USING oErr
      Snap( "bad udf " + oErr:Operation + " / " + oErr:Description, 0, 0 )
   END

   ErrorBlock( {| e | DefError( e ) } )
   // display only
   ? DbEdit( 1, 1, 8, 40, , .F. )
   Snap( "display only", 0, 10 )
   CLS
   // no user function: Down, Right, Enter ends
   // typed-ahead keys would all go before DE_INIT: the first display types them
   Feed( Chr( K_DOWN ) + Chr( K_RIGHT ) + Chr( K_DOWN ) + Chr( K_ENTER ) )
   ? DbEdit( 1, 1, 8, 40, { "Feed() + NAME", "NUM" } )
   Snap( "no udf enter " + LTrim( Str( RecNo() ) ), 0, 10 )
   CLS
   // .T. is the same as no user function; Esc ends
   Feed( Chr( K_CTRL_PGDN ) + Chr( K_DOWN ) + Chr( K_ESC ) )
   ? DbEdit( 1, 1, 8, 40, { "Feed() + NAME" }, .T. )
   Snap( "udf .T. esc " + LTrim( Str( RecNo() ) ), 0, 10 )
   CLS
   // block user function: moves the record, asks for append mode
   GO TOP
   Feed( "m" + Chr( K_DOWN ) + Chr( K_DOWN ) + "r" + Chr( K_UP ) + "q" )
   ? DbEdit( 1, 1, 8, 40, { "Feed() + NAME", "NUM" }, {| m, c, o | DeUdf( m, c, o, @nStep ) } )
   Snap( "block udf " + LTrim( Str( RecNo() ) ), 0, 10 )
   CLS
   // append mode (3, not in dbedit.ch), then a record appended by the user function
   GO TOP
   Feed( Chr( K_CTRL_PGDN ) + "a" + Chr( K_DOWN ) + Chr( K_DOWN ) + Chr( K_UP ) + "n" + "q" )
   ? DbEdit( 1, 1, 8, 40, { "Feed() + NAME", "NUM" }, {| m, c, o | DeUdf( m, c, o, @nStep ) } )
   Snap( "append " + LTrim( Str( RecNo() ) ) + " " + LTrim( Str( LastRec() ) ), 0, 10 )
   CLS
   // empty table
   ZAP
   KEYBOARD Chr( K_DOWN ) + "q"
   ? DbEdit( 1, 1, 8, 40, , {| m, c, o | DeUdf( m, c, o, @nStep ) } )
   Snap( "empty", 0, 10 )
   CLS
   // Eof at start goes to the last record
   APPEND BLANK
   FIELD->NAME := "One"
   APPEND BLANK
   FIELD->NAME := "Two"
   GO BOTTOM
   SKIP
   KEYBOARD Chr( K_ESC )
   ? DbEdit( 1, 1, 8, 40 ), RecNo(), Row(), Col()
   Snap( "eof start", 0, 10 )
   SnapClose()
   RETURN

STATIC FUNCTION DefError( e )
   QOut( "error " + e:Description )
   QUIT
   RETURN NIL

// Types cKeys at its second call (the first is the memo test of DbEdit()).
FUNCTION Feed( cKeys )
   STATIC s_cKeys := "", s_nCalls := 0
   IF cKeys != NIL
      s_cKeys := cKeys
      s_nCalls := 0
   ELSEIF ++s_nCalls == 2
      KEYBOARD s_cKeys
   ENDIF
   RETURN ""

FUNCTION DeUdf( nMode, nCol, oB, nStep )
   LOCAL nKey := LastKey()
   nStep++
   Snap( "step " + LTrim( Str( nStep ) ) + " mode " + LTrim( Str( nMode ) ) + " col " + LTrim( Str( nCol ) ) + ;
      " rec " + LTrim( Str( RecNo() ) ) + " eof " + iif( Eof(), "T", "F" ) + " key " + LTrim( Str( nKey ) ) + ;
      " cargo " + iif( ValType( oB:Cargo ) == "L", iif( oB:Cargo, "T", "F" ), "?" ), 0, 10 )
   IF nMode == DE_EXCEPT
      DO CASE
      CASE nKey == Asc( "m" )
         dbGoto( 4 )
      CASE nKey == Asc( "a" )
         RETURN 3
      CASE nKey == Asc( "n" )
         APPEND BLANK
         FIELD->NAME := "Added"
         RETURN DE_REFRESH
      CASE nKey == Asc( "r" )
         RETURN DE_REFRESH
      CASE nKey == Asc( "q" )
         RETURN DE_ABORT
      ENDCASE
   ENDIF
   RETURN DE_CONT

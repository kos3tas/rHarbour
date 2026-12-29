// rharbour-test: args --gt dump
// TBrowse: cursor moves, panning, paging, GoTop/GoBottom, hit flags, Freeze.
// Snapshots of the screen (text and colour attributes) go to stdout;
// the output is that of real xHarbour (GTSTD).
#include "tbsnap.ch"
#include "inkey.ch"
#include "tbrowse.ch"

PROCEDURE Main()
   LOCAL oB, n, aData := {}, nPos := 1, i
   LOCAL aStages
   FOR n := 1 TO 40
      AAdd( aData, { n, "Name number " + LTrim( Str( n ) ), Replicate( Chr( 64 + n % 26 ), 12 ), n * 100, n % 2 == 0, "City " + Str( n, 3 ), "Street " + Str( n * 7, 4 ), n / 3 } )
   NEXT
   SnapOpen()
   SetColor( "W/N,N/W" )
   CLS
   oB := TBrowseNew( 1, 1, 12, 50 )
   oB:SkipBlock := {| k | ASkip( k, @nPos, Len( aData ) ) }
   oB:GoTopBlock := {|| nPos := 1 }
   oB:GoBottomBlock := {|| nPos := Len( aData ) }
   oB:ColSep := "|"
   oB:HeadSep := "-"
   oB:AddColumn( TBColumnNew( "Col1", {|| aData[ nPos, 1 ] } ) )
   oB:AddColumn( TBColumnNew( "Col2", {|| aData[ nPos, 2 ] } ) )
   oB:AddColumn( TBColumnNew( "Col3", {|| aData[ nPos, 3 ] } ) )
   oB:AddColumn( TBColumnNew( "Col4", {|| aData[ nPos, 4 ] } ) )
   oB:AddColumn( TBColumnNew( "Col5", {|| aData[ nPos, 5 ] } ) )
   oB:AddColumn( TBColumnNew( "Col6", {|| aData[ nPos, 6 ] } ) )
   oB:AddColumn( TBColumnNew( "Col7", {|| aData[ nPos, 7 ] } ) )
   oB:AddColumn( TBColumnNew( "Col8", {|| aData[ nPos, 8 ] } ) )
   aStages := { ;
      { "start", "" }, ;
      { "right x3", Chr( K_RIGHT ) + Chr( K_RIGHT ) + Chr( K_RIGHT ) }, ;
      { "right x2", Chr( K_RIGHT ) + Chr( K_RIGHT ) }, ;
      { "end", Chr( K_END ) }, ;
      { "home", Chr( K_HOME ) }, ;
      { "panend", Chr( K_CTRL_END ) }, ;
      { "left x2", Chr( K_LEFT ) + Chr( K_LEFT ) }, ;
      { "panleft", Chr( K_CTRL_LEFT ) }, ;
      { "panright", Chr( K_CTRL_RIGHT ) }, ;
      { "panhome", Chr( K_CTRL_HOME ) }, ;
      { "down x12", Replicate( Chr( K_DOWN ), 12 ) }, ;
      { "pgdn", Chr( K_PGDN ) }, ;
      { "pgdn x3", Replicate( Chr( K_PGDN ), 3 ) }, ;
      { "up x2", Chr( K_UP ) + Chr( K_UP ) }, ;
      { "bottom", Chr( K_CTRL_PGDN ) }, ;
      { "pgup", Chr( K_PGUP ) }, ;
      { "top", Chr( K_CTRL_PGUP ) }, ;
      { "up", Chr( K_UP ) }, ;
      { "pgup at top", Chr( K_PGUP ) } }
   FOR i := 1 TO Len( aStages )
      IF ! Empty( aStages[ i, 2 ] )
         KEYBOARD aStages[ i, 2 ]
      ENDIF
      DO WHILE .T.
         oB:ForceStable()
         IF NextKey() == 0
            EXIT
         ENDIF
         oB:ApplyKey( Inkey() )
      ENDDO
      Snap( aStages[ i, 1 ] + " " + Str( oB:RowPos, 3 ) + Str( oB:ColPos, 3 ) + Str( nPos, 3 ) + Str( oB:LeftVisible, 3 ) + Str( oB:RightVisible, 3 ) + " " + iif( oB:HitTop, "T", "-" ) + iif( oB:HitBottom, "B", "-" ), 0, 13 )
   NEXT
   oB:Freeze := 1
   oB:ForceStable()
   Snap( "freeze", 0, 13 )
   KEYBOARD Replicate( Chr( K_RIGHT ), 5 )
   DO WHILE NextKey() != 0
      oB:ApplyKey( Inkey() )
      oB:ForceStable()
   ENDDO
   Snap( "freeze right x5 " + Str( oB:ColPos, 3 ) + Str( oB:LeftVisible, 3 ) + Str( oB:RightVisible, 3 ), 0, 13 )
   oB:PanHome()
   oB:ForceStable()
   Snap( "freeze panhome " + Str( oB:ColPos, 3 ) + Str( oB:LeftVisible, 3 ) + Str( oB:RightVisible, 3 ), 0, 13 )
   SnapClose()
   RETURN

STATIC FUNCTION ASkip( n, nPos, nLen )
   LOCAL nOld := nPos
   nPos := Max( 1, Min( nLen, nPos + n ) )
   RETURN nPos - nOld

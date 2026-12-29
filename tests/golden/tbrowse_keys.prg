// rharbour-test: args --gt dump
// TBrowse: ApplyKey loop over an array, ColorBlock, headings on two lines, footing.
// Snapshots of the screen (text and colour attributes) go to stdout;
// the output is that of real xHarbour (GTSTD).
#include "tbsnap.ch"
#include "inkey.ch"
#include "tbrowse.ch"

PROCEDURE Main()
   LOCAL oB, nKey, n, oCol, s_aData := {}, s_nPos := 1
   FOR n := 1 TO 30
      AAdd( s_aData, { "Item " + Str( n, 2 ), n * 1.5, Date() - n, n % 3 == 0 } )
   NEXT
   SnapOpen()
   SetColor( "W/B,N/W,GR+/B" )
   CLS
   oB := TBrowseNew( 2, 5, 15, 60 )
   oB:SkipBlock := {| n | ASkip( n, @s_nPos, Len( s_aData ) ) }
   oB:GoTopBlock := {|| s_nPos := 1 }
   oB:GoBottomBlock := {|| s_nPos := Len( s_aData ) }
   oB:HeadSep := "-+-"
   oB:ColSep := " | "
   oB:FootSep := "=+="
   oCol := TBColumnNew( "Name", {|| s_aData[ s_nPos, 1 ] } )
   oCol:Footing := "Total"
   oB:AddColumn( oCol )
   oB:AddColumn( TBColumnNew( "Amount;(CZK)", {|| s_aData[ s_nPos, 2 ] } ) )
   oCol := TBColumnNew( "Flag", {|| s_aData[ s_nPos, 4 ] } )
   oCol:ColorBlock := {| l | iif( l, { 3, 2 }, { 1, 2 } ) }
   oB:AddColumn( oCol )
   oB:AddColumn( TBColumnNew( "Rec", {|| s_nPos } ) )
   @ 0, 0 SAY Str( oB:RowCount ) + Str( oB:ColCount )
   KEYBOARD Chr( K_DOWN ) + Chr( K_DOWN ) + Chr( K_PGDN ) + Chr( K_RIGHT ) + Chr( K_DOWN ) + Chr( K_END ) + Chr( K_ESC )
   DO WHILE .T.
      oB:ForceStable()
      nKey := Inkey( 0 )
      IF oB:ApplyKey( nKey ) == TBR_EXIT
         EXIT
      ENDIF
   ENDDO
   Snap( "end" + Str( oB:RowPos ) + Str( oB:ColPos ) + Str( s_nPos ) + Str( oB:RowCount ) + Str( oB:LeftVisible ) + Str( oB:RightVisible ), 0, 18 )
   SnapClose()
   RETURN

STATIC FUNCTION ASkip( n, nPos, nLen )
   LOCAL nOld := nPos
   nPos := Max( 1, Min( nLen, nPos + n ) )
   RETURN nPos - nOld

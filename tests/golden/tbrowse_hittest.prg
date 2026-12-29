// rharbour-test: args --gt dump
// TBrowse:HitTest() over every cell of the window (border, headings, separators,
// footings, frozen column, panned columns), mRowPos/mColPos, TBMouse(), mouse keys
// in the default key set. Snapshots go to stdout; the output is that of real
// xHarbour (GTSTD).
#include "tbsnap.ch"
#include "inkey.ch"
#include "button.ch"

PROCEDURE Main()
   LOCAL aData := {}, nPos := 1, oB, n, a
   FOR n := 1 TO 30
      AAdd( aData, { n, "Name " + LTrim( Str( n ) ), n * 3.25, n % 2 == 0, "Extra text " + LTrim( Str( n ) ) } )
   NEXT
   SnapOpen()
   CLS
   oB := TBrowseNew( 2, 2, 14, 50 )
   oB:Border := "+-+|+-+|"
   oB:HeadSep := "=+="
   oB:FootSep := "-+-"
   oB:ColSep := " | "
   oB:GoTopBlock := {|| nPos := 1 }
   oB:GoBottomBlock := {|| nPos := Len( aData ) }
   oB:SkipBlock := {| n | Skipper( n, @nPos, Len( aData ) ) }
   FOR n := 1 TO 5
      oB:AddColumn( TBColumnNew( { "No", "Name;first", "Price", "Flag", "Remark" }[ n ], MakeBlock( aData, n, {|| nPos } ) ) )
   NEXT
   oB:GetColumn( 3 ):Footing := "Sum"
   ? "before", oB:HitTest( 5, 5 ), oB:mRowPos, oB:mColPos
   oB:ForceStable()
   Map( oB, "plain" )
   oB:Freeze := 1
   oB:PanEnd()
   oB:ForceStable()
   Map( oB, "frozen panned" )
   ? TBMouse( oB, 8, 10 ), oB:RowPos, oB:ColPos, nPos
   ? TBMouse( oB, 3, 10 ), oB:RowPos, oB:ColPos
   oB:ForceStable()
   ? TBMouse( oB, 6, 4 ), oB:RowPos, oB:ColPos, nPos
   oB:ForceStable()
   oB:SetKey( 0 )
   ? Len( oB:aKeys )
   FOR EACH a IN oB:aKeys
      ?? " " + LTrim( Str( a[ 1 ] ) )
   NEXT
   SET EVENTMASK TO INKEY_ALL
   ? oB:mRowPos, oB:mColPos
   Snap( "end", 0, 20 )
   SnapClose()
   RETURN

STATIC PROCEDURE Map( oB, cTitle )
   LOCAL nRow, nCol, cLine, nHit
   Snap( cTitle, 0, 16 )
   FOR nRow := 1 TO 15
      cLine := ""
      FOR nCol := 1 TO 51
         nHit := oB:HitTest( nRow, nCol )
         cLine += SubStr( "0123456789ABCDEFGHIJKLMNOP", AScan( { HTNOWHERE, HTTOPLEFT, HTTOP, HTTOPRIGHT, HTRIGHT, HTBOTTOMRIGHT, HTBOTTOM, HTBOTTOMLEFT, HTLEFT, HTCELL, HTHEADING, HTFOOTING, HTHEADSEP, HTFOOTSEP, HTCOLSEP }, nHit ), 1 )
      NEXT
      FWrite( SnapFile(), cLine + Chr( 10 ) )
   NEXT
   FWrite( SnapFile(), "mpos" )
   FOR nCol := 1 TO 51 STEP 5
      oB:HitTest( 8, nCol )
      FWrite( SnapFile(), " " + LTrim( Str( oB:mRowPos ) ) + "/" + LTrim( Str( oB:mColPos ) ) )
   NEXT
   FWrite( SnapFile(), Chr( 10 ) )
   RETURN

STATIC FUNCTION MakeBlock( aData, n, bPos )
   RETURN {|| aData[ Eval( bPos ), n ] }

STATIC FUNCTION Skipper( nWant, nPos, nLen )
   LOCAL nOld := nPos
   nPos := Max( 1, Min( nLen, nPos + nWant ) )
   RETURN nPos - nOld

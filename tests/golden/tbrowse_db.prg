// rharbour-test: args --gt dump
// TBrowse: TBrowseDB, border, colour indexes, ColorRect, Hilite, ColPos/RowPos, Ins/Del/SetColumn, SetKey, empty filter.
// Snapshots of the screen (text and colour attributes) go to stdout;
// the output is that of real xHarbour (GTSTD).
#include "tbsnap.ch"
#include "inkey.ch"
#include "tbrowse.ch"

PROCEDURE Main()
   LOCAL oB, oCol, n, aStruct
   SET DATE TO ANSI
   SnapOpen()
   aStruct := { { "NAME", "C", 10, 0 }, { "QTY", "N", 6, 2 }, { "DT", "D", 8, 0 }, { "OK", "L", 1, 0 } }
   dbCreate( "tb3data", aStruct )
   USE tb3data NEW EXCLUSIVE
   FOR n := 1 TO 6
      dbAppend()
      FIELD->NAME := "Rec" + LTrim( Str( n ) )
      FIELD->QTY := n * 2.5
      FIELD->DT := SToD( "20240101" ) + n
      FIELD->OK := n % 2 == 0
   NEXT
   dbGoTop()
   SetColor( "W/N,N/W,GR+/N,B/W,R/N" )
   CLS
   oB := TBrowseDB( 2, 2, 14, 60 )
   oB:Border := "+-+|+-+|"
   oB:ColorSpec := "W/B, N/W, GR+/B, BG/B, R+/B"
   oB:HeadSep := "=#="
   oB:ColSep := " # "
   oB:FootSep := "~"
   oCol := TBColumnNew( "Name;of rec", {|| FIELD->NAME } )
   oCol:Footing := "Sum;line2"
   oCol:DefColor := { 3, 2 }
   oB:AddColumn( oCol )
   oCol := TBColumnNew( "Qty", {|| FIELD->QTY } )
   oCol:Picture := "@E 999.99"
   oCol:ColorBlock := {| x | iif( x > 10, { 5, 2 }, { 1, 2 } ) }
   oCol:HeadSep := "*"
   oB:AddColumn( oCol )
   oB:AddColumn( TBColumnNew( "Date", {|| FIELD->DT } ) )
   oCol := TBColumnNew( "OK", {|| FIELD->OK } )
   oCol:Width := 5
   oB:AddColumn( oCol )
   oCol := TBColumnNew( "Recno", {|| RecNo() } )
   oCol:Footing := "end"
   oB:AddColumn( oCol )
   oB:ForceStable()
   Snap( "db start " + Str( oB:RowCount ), 0, 16 )
   oB:Down():Down():Down()
   oB:ForceStable()
   Snap( "down x3 " + Str( RecNo() ), 0, 16 )
   oB:PageDown()
   oB:ForceStable()
   Snap( "pgdn " + Str( RecNo() ) + Str( oB:RowPos ), 0, 16 )
   oB:Down()
   oB:ForceStable()
   Snap( "down at end " + Str( RecNo() ) + iif( oB:HitBottom, " B", " -" ), 0, 16 )
   oB:ColorRect( { 1, 1, 2, 3 }, { 4, 5 } )
   Snap( "colorrect " + Str( RecNo() ), 0, 16 )
   oB:Up()
   oB:ForceStable()
   Snap( "up after rect", 0, 16 )
   oB:RefreshCurrent()
   oB:ForceStable()
   oB:AutoLite := .F.
   oB:Right()
   oB:ForceStable()
   Snap( "autolite off right " + Str( oB:ColPos ), 0, 16 )
   oB:Hilite()
   Snap( "hilite", 0, 16 )
   oB:Right()
   oB:ForceStable()
   Snap( "hilite right", 0, 16 )
   oB:DeHilite()
   oB:AutoLite := .T.
   oB:ColPos := 5
   Snap( "colpos 5 " + Str( oB:ColPos ), 0, 16 )
   dbGoTo( 4 )
   oB:RowPos := 3
   oB:RefreshAll()
   oB:ForceStable()
   Snap( "rowpos 3 rec 4 " + Str( RecNo() ) + Str( oB:RowPos ), 0, 16 )
   oB:InsColumn( 2, TBColumnNew( "Ins", {|| "x" } ) )
   oB:DelColumn( 4 )
   oB:ForceStable()
   Snap( "ins del " + Str( oB:ColCount ) + Str( oB:ColPos ), 0, 16 )
   oCol := oB:SetColumn( 1, TBColumnNew( "New1", {|| Upper( FIELD->NAME ) } ) )
   oB:Configure()
   oB:ForceStable()
   Snap( "setcolumn " + oCol:Heading + " " + oB:GetColumn( "ins" ):Heading + Str( oB:GetColPos( "Recno" ) ), 0, 16 )
   oB:SetKey( Asc( "x" ), {| o, k | o:GoBottom(), 7 } )
   n := oB:ApplyKey( Asc( "x" ) )
   oB:ForceStable()
   Snap( "setkey x " + Str( n ) + Str( oB:ApplyKey( Asc( "q" ) ) ) + Str( oB:ApplyKey( K_ESC ) ) + Str( RecNo() ), 0, 16 )
   oB:GoTop()
   oB:Freeze := 2
   oB:PanEnd()
   oB:ForceStable()
   Snap( "freeze 2 panend " + Str( oB:ColPos ) + Str( oB:LeftVisible ), 0, 16 )
   SET FILTER TO .F.
   oB:GoTop()
   oB:ForceStable()
   Snap( "empty " + Str( RecNo() ) + Str( oB:RowPos ), 0, 16 )
   USE
   FErase( "tb3data.dbf" )
   SnapClose()
   RETURN

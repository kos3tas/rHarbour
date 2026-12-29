// rharbour-test: args --gt dump --codepage CS852
// The screen according to xHarbour (hbgtcore.c, gtapi.c, console.c, box.c,
// scroll.c, saverest.c): the driver DUMP prints the screen at the end.
#include "box.ch"

PROCEDURE Main()
   LOCAL cScr, i

   OutStd( MaxRow(), MaxCol(), hb_gtVersion(), IsColor(), hb_OsNewLine() )
   CLS
   @ 0, 0 SAY "Row/Col:"
   OutStd( Row(), Col(), hb_OsNewLine() )
   @ 1, 1 TO 4, 12
   OutStd( "box cursor", Row(), Col(), hb_OsNewLine() )
   @ 2, 2 SAY "first"
   @ 3, 2 SAY 12.5 PICTURE "@Z 999.99"
   @ 1, 14 TO 4, 25 DOUBLE
   @ 2, 15 SAY .T.
   DispBox( 1, 27, 4, 38, B_SINGLE + "." )
   DispBox( 1, 40, 4, 44, "AB" )
   hb_DispBox( 1, 46, 1, 50, "+-+|+-+|" )
   OutStd( "hb_dispbox cursor", Row(), Col(), hb_OsNewLine() )
   @ 5, 10 CLEAR TO 5, 20
   DispOutAt( 6, 70, "end of the line is cut" )
   OutStd( "dispoutat", Row(), Col(), hb_OsNewLine() )
   hb_DispOutAt( 7, 0, "cursor kept" )
   OutStd( "hb_dispoutat", Row(), Col(), hb_OsNewLine() )

   // Scroll() and saving the screen
   FOR i := 0 TO 3
      DispOutAt( 9 + i, 0, "line " + Str( i, 1 ) )
   NEXT
   Scroll( 9, 0, 12, 9, 1 )
   Scroll( 9, 20, 12, 30 )
   cScr := SaveScreen( 2, 2, 3, 6 )
   OutStd( "save", Len( cScr ), Left( cScr, 1 ), Asc( SubStr( cScr, 2 ) ), hb_OsNewLine() )
   RestScreen( 13, 2, 14, 6, cScr )
   RestScreen( 13, 10, 13, 14, "x" + Chr( 7 ) + "yz" )
   SAVE SCREEN TO cScr
   OutStd( "screen", Len( cScr ), hb_OsNewLine() )

   // Colours of cells
   SetColor( "GR+/B,W/R" )
   @ 15, 0 SAY "color"
   cScr := SaveScreen( 15, 0, 15, 0 )
   OutStd( "color", Asc( SubStr( cScr, 2 ) ), hb_OsNewLine() )
   @ 15, 6 SAY "x" COLOR "N/W"
   OutStd( "say color", Asc( SubStr( SaveScreen( 15, 6, 15, 6 ), 2 ) ), SetColor(), hb_OsNewLine() )
   ColorSelect( 1 )
   @ 15, 8 SAY "e"
   OutStd( "enhanced", Asc( SubStr( SaveScreen( 15, 8, 15, 8 ), 2 ) ), hb_OsNewLine() )
   SET COLOR TO
   hb_Shadow( 1, 1, 4, 12 )
   OutStd( "shadow", Asc( SubStr( SaveScreen( 5, 3, 5, 3 ), 2 ) ), hb_OsNewLine() )

   // ? and line wrapping, scrolling of the screen on the last row
   SetPos( 17, 75 )
   ?? "longer text"
   OutStd( "wrap", Row(), Col(), hb_OsNewLine() )
   SetPos( MaxRow(), 0 )
   ?? "last row"
   ? "moved"
   OutStd( "scroll", Row(), Col(), hb_OsNewLine() )
   DispBegin()
   OutStd( "dispcount", DispCount(), hb_OsNewLine() )
   DispEnd()
   SetPos( 20, 0 )
   ?? "back" + Chr( 8 ) + Chr( 8 ) + "X"
   SetPos( 21, 0 )
   SetCursor( 0 )
   OutStd( "cursor", SetCursor(), SetCursor( 1 ), SetCursor(), hb_OsNewLine() )

   RETURN

// Stream output according to GTCGI of xHarbour (gtcgi.c, console.c, set.c):
// ?, ??, @ SAY and DispOutAt() without a screen driver.

PROCEDURE Main()
   LOCAL n

   ? "first", .T., .F., NIL, 12
   ?? "|"
   ? Row(), Col()
   @ 5, 10 SAY "say"
   ?? "|"
   DispOutAt( 3, 4, "at" )
   DispOutAt( 3, 2, "back" )
   ? hb_gtVersion(), IsColor(), MaxRow(), MaxCol()
   ? SetColor(), SetColor( "W+/B" ), SetColor()
   ? hb_ColorToN( "W+/B" ), hb_NToColor( 0x4E ), hb_ColorIndex( "W/N, N/W ,R/G", 1 )
   SET COLOR TO R/G, B/W
   ? SetColor()
   SET COLOR TO
   ? SetColor()
   OutStd( "outstd" )
   ? DevOut( .T. ), DispOut( "x" )
   @ 1, 1 SAY 3.5 PICTURE "@E 99.99"

   // SET CONSOLE OFF and the file of ALTERNATE
   SET ALTERNATE TO alt
   SET ALTERNATE ON
   ? "to the file and to the screen"
   SET CONSOLE OFF
   ? "only to the file"
   SET CONSOLE ON
   SET ALTERNATE OFF
   ? "only the screen"
   CLOSE ALTERNATE
   ? "alt.txt:", StrTran( MemoRead( "alt.txt" ), hb_OsNewLine(), "|" )
   ? Set( _SET_CONSOLE ), Set( _SET_ALTFILE ), Set( _SET_TYPEAHEAD ), Set( _SET_EVENTMASK )
   n := Set( _SET_CURSOR, 0 )
   ? n, Set( _SET_CURSOR ), SetCursor( 1 )
   ? Set( _SET_COLOR ), Set( _SET_DELIMCHARS ), Set( _SET_DEVICE )
   CLS
   ? "after CLS", Row(), Col()

   RETURN

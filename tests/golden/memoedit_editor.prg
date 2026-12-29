// HBEditor: editing keys, word wrap, scrolling and GetText(), the state
// after each step (the display goes to the stream).
#include "inkey.ch"
PROCEDURE Main()
   LOCAL o, cT := "", i
   FOR i := 4 TO 7
      cT += "Line " + LTrim( Str( i ) ) + " alpha beta gamma delta" + Chr(13) + Chr(10)
   NEXT
   Set( 29, .T. )
   DispBegin()
   Set( 32, .F. )
   o := HBEditor():New( cT, 1, 2, 6, 25, .T. )
   Dump( o, "init" )
   o:Down(); o:Down(); Dump( o, "down2" )
   o:DelWordRight(); Dump( o, "delwordright" )
   o:Edit( K_RIGHT ); o:Edit( K_RIGHT ); Dump( o, "right2" )
   o:Edit( K_END ); Dump( o, "end" )
   o:Edit( K_DEL ); Dump( o, "del" )
   o:Edit( K_HOME ); o:Edit( K_BS ); Dump( o, "home-bs" )
   o:Edit( K_BS ); Dump( o, "bs" )
   o:Edit( K_RETURN ); Dump( o, "enter" )
   FOR i := 1 TO 30
      o:Edit( Asc( SubStr( "The quick brown fox jumps over", i, 1 ) ) )
   NEXT
   Dump( o, "typed" )
   o:Edit( K_CTRL_LEFT ); o:Edit( K_CTRL_LEFT ); Dump( o, "ctrl-left2" )
   o:Edit( K_CTRL_RIGHT ); Dump( o, "ctrl-right" )
   o:Edit( K_UP ); o:Edit( K_DEL ); o:Edit( K_DEL ); Dump( o, "up-del2" )
   o:Edit( K_TAB ); Dump( o, "tab" )
   o:Edit( K_LEFT ); o:Edit( K_LEFT ); o:Edit( K_LEFT ); Dump( o, "left3" )
   o:Edit( K_CTRL_PGDN ); Dump( o, "ctrl-pgdn" )
   o:Edit( K_CTRL_HOME ); Dump( o, "ctrl-home" )
   o:Edit( K_PGDN ); Dump( o, "pgdn" )
   o:Edit( K_CTRL_PGUP ); Dump( o, "ctrl-pgup" )
   o:Edit( K_INS ); o:Edit( Asc( "Q" ) ); Dump( o, "ovr-Q" )
   ? StrTran( o:GetText( .T. ), Chr(141)+Chr(10), "~" )
   ? StrTran( o:GetText( .F. ), Chr(141)+Chr(10), "~" )
RETURN

STATIC PROCEDURE Dump( o, cWhat )
   LOCAL i
   ? cWhat, "row", o:nRow, "col", o:nCol, "first", o:nFirstRow, o:nFirstCol, "phys", o:Row(), o:Col()
   FOR i := 1 TO Len( o:aText )
      ? "  [" + o:aText[ i ]:cText + "]", o:aText[ i ]:lSoftCR
   NEXT
RETURN

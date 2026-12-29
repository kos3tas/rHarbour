/* Frames, windows and lists of JavaScript of the library xhb. */
#include "html.ch"
PROCEDURE Main()
   LOCAL oF, oW, oL, o
   NEW FRAMEPAGE TITLE "F" FILE "f.htm" OF oF
   FRAMESET ROWS "10%","*" ONLOAD "a" OF oF
   FRAME NAME "x" URL "y" NOBORDER NORESIZE SCROLLING NO TARGET "t" MARGINWIDTH 1 OF oF
   FRAME URL "z" OF oF
   ENDSET oF
   END FRAMEPAGE oF
   oL := TJsList():New( "m", .T., 100 )
   oL:NewNode( "n1" )
   oL:AddItem( "i1", "u1" )
   oL:AddLink( "i2", "u2", , "red" )
   oL:EndNode( "n1", "Cap" )
   oL:Build( 1, 2 )
   oL:Put( "l.htm" )
   DEFINE CGI TITLE "x" OF o
   oW := JWindow():New( "w1", "u" )
   oW:Put()
   oW:title := "T"; oW:bgColor := "red"; oW:style := "s"
   oW:Begin()
   oW:QOut( "abc" ); oW:Write( "def" ); oW:Bold( .T. )
   oW:End()
   oW:SetSize( 1, 2, 3, 4 )
   oW:ImageURL( "i", "u", 10, 1 )
   o:CgiClose()
   OutStd( Chr( 10 ), StrTran( MemoRead( "f.htm" ), Chr( 13 ) ), StrTran( MemoRead( "l.htm" ), Chr( 13 ) ) )
FErase( "f.htm" ) ; FErase( "l.htm" )
RETURN


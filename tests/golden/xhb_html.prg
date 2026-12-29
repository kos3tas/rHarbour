/* A page made by the commands of html.ch and htmlform.ch. */
#include "html.ch"
PROCEDURE Main()
   LOCAL o, oFrm, oBut, oSel, oTxt, c
   DEFINE HTML FILE "h1.htm" TITLE "Test" BGCOLOR "white" TEXTCOLOR "black" ;
      ONLOAD "go()" LINKCOLOR "red" VLINKCOLOR "blue" STYLE "p {}" JAVASOURCE "a.js" ;
      SERVERSOURCE "s.js" BASEURL "http://x/" BASETARGET "t" REFRESH 5 REFRESHURL "u" STYLESHEET "s.css" ;
      TOPMARGIN 1 LEFTMARGIN 2 MARGINHEIGHT 3 MARGINWIDTH 4 NOF "n" OF o
   DEFINE FONT "Arial" BOLD SIZE 3 COLOR "red" OF o
   END FONT OF o
   SET FONT "Arial" BOLD SIZE 2 COLOR "blue" OF o
   START FONT "Courier" ITALIC OF o
   END FONT OF o
   SAY "Hello" OF o
   SAY "Bold" TYPE "<B><I>" COLOR "green" SIZE 4 IN o
   o:SayColor( "x", "red" ); o:QQOut( "qq" ); o:QOut( "q" ); o:Write( "w" ); o:WriteLn( "wl" ); o:Space( 3 )
   o:MultiCol( "abc", 3 ); o:SetCenter( .T. ); o:SetCenter( .F. )
   o:Span( "s", "st" ); o:PutHeading( "Head", 2, .T. ); o:HLine(); o:HLine( 1, 50, .F. )
   o:Paragraph(); o:Paragraph( .F. ); o:Paragraph( .T., "RIGHT", "z" ); o:PutParagraph(); o:PutBreak()
   COMMENT "note" OF o
   LINKNAME "here" OF o
   MARQUEE "run" WIDTH 50 HEIGHT 20 LOOP 3 RIGHT SLIDE ONCLICK "c()" OF o
   START MARQUEE LOOP "x" OF o
   END MARQUEE OF o
   LINK "u.htm" TEXT "txt" OF o
   LINK "u.htm" TEXT "txt" FONT "Arial" SIZE 2 STYLE "s" FONTCOLOR "red" BOLD ONCLICK "c()" ONMOUSEOVER "a()" ONMOUSEOUT "b()" TARGET "t" BREAK CLASS "k" OF o
   LINK "u.htm" IMAGE "i.gif" WIDTH 10 HEIGHT "5%" BORDER 0 NAME "n" ALT "a" TARGET "t" BREAK CLASS "k" ID "d" HSPACE 3 ALIGN LEFT OF o
   IMAGE "i.gif" BORDER 1 HEIGHT 10 WIDTH 20 NAME "n" ALT "a" ID "d" MAP "#m" HSPACE 2 ALIGN CENTER BREAK OF o
   IMAGE "i.gif" URL "u" BORDER 1 OF o
   LINKS "u" TEXT "t" IMAGE "i.gif" BORDER 2 OF o
   DEFINE TABLE COLS 3 BORDER 1 WIDTH 98 HEIGHT "50%" COLORFORE "red" BGCOLOR "blue" COLORDARK "a" COLORLIGHT "b" BORDERCOLOR "c" CELLPADDING 1 CELLSPACING 2 STYLE "s" 3D RROWS ID "i" NOF "n" BGIMAGE "g" OF o
   DEFINE TABLE HEADER TEXT "H1" COLOR "red" LEFT FONT "Arial" SIZE 2 FONTCOLOR "x" HEIGHT 10 OF o
   TABLE ROW COLOR "red" OF o
   DEFINE CELL COLOR "red" ALIGN RIGHT WIDTH 10 HEIGHT "3%" ROWSPAN 2 COLSPAN 3 NOWRAP CLASS "c" BORDERCOLOR "b" OF o
   o:Write( "cell" )
   CELLEND OF o
   TABLE CELL WIDTH "5" LEFT OF o
   CELLEND OF o
   ROWEND OF o
   TABLEEND OF o
   o:NewList(); o:ListItem(); o:EndList()
   PUSH BUTTON NAME "n" CAPTION "c" ONCLICK "d()" CGIAPP "e" STYLE "s" ID "i" OF o
   BUTTON NAME "n" CAPTION "c" ONCLICK "d()" CGIAPP "e" STYLE "s" ID "i" OF o
   END BUTTON OF o
   INLINE FRAME NAME "n" SRC "s" HEIGHT 1 WIDTH 2 MARGINHEIGHT 3 MARGINWIDTH 4 SCROLLING NOBORDER ALIGN "left" OF o
   CREATE OBJECT NAME "n" TYPE "t" CLASSID "c" CODE "o" CODEBASE "b" HEIGHT 1 WIDTH 2 DISABLED OF o
   OBJECT PARAM NAME "p" VALUE "v" OF o
   END OBJECT OF o
   MAP "m" OF o
   AREA SHAPE "rect" ALT "a" COORD "1,2" URL "u" OF o
   MAPEND OF o
   COUNTER NUMBER 12 DIGITS 4 OF o
   o:StartJava(); o:PutJavaSource( "a" ); o:PutJava( "b" ); o:EndJava(); o:ServerCode( "q" )
   o:NewForm(); o:FormEdit( , "e", 12, 5 ); o:FormEdit( "text", "e", "" ); o:FormSubmit( "s" ); o:FormReset( "r" ); o:FormImage( "", "n", "f" ); o:EndForm()
   BackButton( , o )
   DEFINE FORM oFrm NAME "f1" ACTION "/cgi" FRAME CAPTION "Cap" CAPCOLOR "navy" WIDTH 80 TARGET "t" ONSUBMIT "s()"
   DEFINE EDIT oBut NAME "name" SIZE 10 MAXCHARS 20 VALUE "abc" ONCHANGE "x()" CAPTION "Name" LABEL IN oFrm
   DEFINE CHECKBOX oBut NAME "chk" CHECKED DISABLED READONLY STYLE "z" ID "q" IN oFrm
   DEFINE SELECT oSel NAME "sel" SIZE 1 IN oFrm
   DEFINE OPTION "One" OF oSel VALUE "1" SELECTED
   ADD OPTION "Two" OF oSel LABEL "l" DISABLED
   LINE BREAK IN oFrm
   SPACE 3 IN oFrm
   TEXT "tt" IN oFrm
   START GROUP "g" IN oFrm
   CONTROL OF oTxt RADIO NAME "r" VALUE "1" CHECKED ONCLICK "o" IN oFrm
   CONTROL SUBMIT NAME "ok" VALUE "Send" IN oFrm
   END GROUP IN oFrm
   BackFormButton( , oFrm )
   BackFormButton( "b.gif" )
   ACTIVATE oFrm
   o:Close()
   OutStd( StrTran( MemoRead( "h1.htm" ), Chr( 13 ) ) )
   OutStd( Chr( 10 ), HtmlFormName(), oFrm:GetControl( "chk" ):Name, HtmlLinkStyle(), HtmlPadL( "a", 3 ), HtmlPadR( "a", 3 ) )
   OutStd( Any2Str( 1.5 ), Any2Str( .T. ), Any2Str( NIL ), Any2Str( "" ), Any2Str( {|| 1 } ), Any2Str( {} ), CgiParseVar( "a=b c" ), ParseString( "a;b;c", ";", 2 ), Chr( 10 ) )
   c := Greek2Html( Chr( 128 ) + Chr( 170 ) + Chr( 224 ) + Chr( 240 ) + Chr( 244 ) + Chr( 245 ) + "a" + Chr( 200 ) )
   OutStd( hb_StrToHex( c ), Chr( 10 ) )
FErase( "h1.htm" )
RETURN

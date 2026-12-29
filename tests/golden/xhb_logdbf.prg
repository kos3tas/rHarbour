/* The log in a table and a table as a page in HTML. */
#include "hblog.ch"
#include "hbclass.ch"
REQUEST DBFCDX
PROCEDURE Main()
   LOCAL n
   hb_InitStandardLog(); hb_StandardLogAdd( hb_LogDbf():New( HB_LOG_INFO, "logd.dbf", "logd.cdx" ) ); hb_StandardLogName( "prog" ); hb_OpenStandardLog()
   LOG "one" PRIORITY 1
   LOG "two" PRIORITY 7
   LOG "three" PRIORITY 3
   CLOSE LOG
   USE logd VIA "DBFCDX"
   DO WHILE ! Eof(); ? priority, AllTrim( progname ), AllTrim( message ), Empty( date ); SKIP; ENDDO
   USE
   FErase( "logd.dbf" ); FErase( "logd.cdx" )
   dbCreate( "bt", { { "ID", "N", 3, 0 }, { "NAME", "C", 5, 0 } } )
   USE bt; dbAppend(); field->id := 1; field->name := "a<b"; dbAppend(); field->id := 2; field->name := ""
   GO TOP
   n := THtml():New( "T", , , , , , , , , , , , , , , , , , , , , , , , , , , .F., "bt.htm" )
   HtmlBrowse( n ); GO TOP; HtmlBrowse( n, "show", .T. ); n:Close()
   USE
   OutStd( Chr( 10 ) + StrTran( MemoRead( "bt.htm" ), Chr( 13 ) ) )
   FErase( "bt.htm" ); FErase( "bt.dbf" )
   RETURN

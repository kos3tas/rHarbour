/* The request of a CGI program, and TCgiFile. */
#include "fileio.ch"

PROCEDURE Main()

   LOCAL o := TCgi():New( "name=Jan+Nov%41k&town=Brno&x==&new=evil&name=2&bad%zz=%" )
   LOCAL i, aLines := {}

   ? o:ClassName(), o:name, o:town, "[" + o:Field( "NAME" ) + "]", "[" + o:Field( "none" ) + "]"
   AEval( o:aQueryFields, {| a | QOut( a[ 1 ] + "=" + a[ 2 ] ) } )
   // a field does not replace a method of the class
   ? o:Field( "new" ), TCgi():New( "" ):ClassName(), Len( TCgi():New( "" ):aQueryFields )
   ? CgiParseVar( "a=b%20c" ), ParseString( "a;b;c", ";", 3 ), HtmlDecodeUrl( "%2B%25+%7e" )

   o := TCgiFile():New( "cgif.txt" )
   ? o:Create(), o:Write( "one" + Chr( 13 ) + Chr( 10 ) + "two" + Chr( 10 ) + "three" )
   o:Close()
   ? o:Exists(), o:Open( FO_READWRITE ), o:FileSize
   DO WHILE ! o:Eof()
      ? "[" + o:ReadLine() + "]", o:Tell(), o:nRecord
   ENDDO
   FOR i := 1 TO 4
      AAdd( aLines, o:PrevLine() )
   NEXT
   ? aLines[ 1 ], aLines[ 2 ], aLines[ 3 ], "[" + aLines[ 4 ] + "]", o:Bof()
   o:Goto( 2 )
   ? o:Buffer, o:MaxPages( 7 )
   o:GoTop()
   o:Skip( 2 )
   ? o:Tell()
   o:GoTop()
   ? Len( o:NextPage( 6 ) ), Len( o:NextPage( 6 ) ), Len( o:PrevPage( 6 ) ), o:nPage
   o:GoTop()
   ? o:ReadByte(), o:ReadInt(), Len( o:ReadAhead( 3 ) ), Len( o:_Read( 2 ) ), o:BytesRead, o:Seek( 5, 0 ), o:ReadStr( 3 )
   o:GoTop()
   ? o:WriteByte( 65 ), o:WriteInt( 16961 ), o:WriteLong( 1145258561 )
   o:Close()
   ? Left( hb_MemoRead( "cgif.txt" ), 7 ), o:Rename( "cgig.txt" ), o:Exists(), FErase( "cgig.txt" )

   RETURN

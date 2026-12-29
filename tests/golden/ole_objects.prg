// rharbour-test: windows
// OLE with objects every Windows has.
#include "hbole.ch"
#include "vt.ch"

PROCEDURE Main()

   Harbour()
   XHarbour()

   RETURN

STATIC PROCEDURE Harbour()

   LOCAL o, x, y, oXml

   ? "win_oleCreateObject"
   ? win_oleClassExists( "Scripting.Dictionary" ), win_oleClassExists( "No.Such" )
   ? ValType( win_oleCreateObject( "No.Such" ) ), win_oleErrorText()
   o := win_oleCreateObject( "Scripting.Dictionary" )
   ? o:ClassName(), win_oleError(), "[" + win_oleErrorText() + "]"
   o:Add( "number", 1 )
   o:Add( "text", "text" )
   o:Add( "double", 1.5 )
   o:Add( "logical", .T. )
   o:Add( "date", SToD( "20240229" ) )
   o:Add( "time", hb_SToT( "20240229123456" ) )
   o:Add( "array", { 1, "x", { .T., NIL } } )
   o:Add( "big", 5000000000 )
   o:Add( "nil", NIL )
   FOR EACH x IN o
      ? x, ValType( o:Item( x ) ), hb_ValToExp( o[ x ] )
   NEXT
   o[ "number" ] := 77
   ? o:Item( "number" ), o:Count, o:Exists( "zz" )
   Failure( {|| o:NoSuch( 1, "a" ) } )
   Failure( {|| o:NoSuchVar := 5 } )
   Failure( {|| win_oleAuto():Foo() } )
   Failure( {|| __oleVariantNew( WIN_VT_I4, "x" ) } )
   o:RemoveAll()
   FOR EACH x IN o
      ? "none"
   NEXT
   x := __oleVariantNew( hb_bitOr( WIN_VT_VARIANT, WIN_VT_ARRAY ), { { 1, 2, 3 }, { "a", "b", "c" } }, 2, 3 )
   ? __oleVariantGetType( x ), hb_ValToExp( __oleVariantGetValue( x ) )
   FOR EACH y IN { WIN_VT_I1, WIN_VT_UI2, WIN_VT_I4, WIN_VT_I8, WIN_VT_R4, WIN_VT_CY, WIN_VT_DECIMAL }
      x := __oleVariantNew( y, 100 )
      ? y, __oleVariantGetType( x ), __oleVariantGetValue( x )
   NEXT
   oXml := win_oleCreateObject( "MSXML2.DOMDocument" )
   ? oXml:loadXML( "<a><b x='1'>one</b><b>two</b></a>" )
   FOR EACH x IN oXml:documentElement:childNodes
      ? x:nodeName, x:text
   NEXT
   ? oXml:documentElement:childNodes[ 1 ]:text, ValType( oXml:selectSingleNode( "//zz" ) )
   ? __oleInvokeMethod( win_oleCreateObject( "Scripting.FileSystemObject" ), "GetBaseName", "c:\x\y.txt" )

   RETURN

STATIC PROCEDURE XHarbour()

   LOCAL o, k, n, x, c

   ? "CreateObject"
   o := CreateObject( "Scripting.Dictionary" )
   ? o:ClassName(), o:cClassName, ValType( o:hObj ), OleError(), Ole2TxtError()
   o:Add( "a", 1 )
   o:Add( "b", "text" )
   o:Add( "c", 1.5 )
   FOR EACH k IN o
      FOR EACH n IN o
         IF n == "b"
            ?? " ", k + n
         ENDIF
      NEXT
      IF k == "b"
         EXIT
      ENDIF
   NEXT
   o[ "a" ] := 77
   ? o[ "a" ], o:Item( "a" ), o:Count
   Failure( {|| o:NoSuch( 1, "a" ) } )
   Failure( {|| CreateObject( "No.Such" ) } )
   Failure( {|| TOleAuto():New( .T. ) } )
   Failure( {|| o * "a" } )

   x := CreateObject( "Scripting.FileSystemObject" )
   n := x:GetFolder( "c:\" )
   ? n:cClassName, ValType( n:OleValue ), n == n:OleValue, n != "x"
   ? x:Invoke( "GetBaseName", "c:\a\b.txt" ), x:Get( "NoSuch" ), Ole2TxtError()

   // Bytes come as a string and go back as bytes.
   x := CreateObject( "MSXML2.DOMDocument" )
   n := x:CreateElement( "bin" )
   n:DataType := "bin.hex"
   n:Text := "00FF41"
   c := n:NodeTypedValue
   ? ValType( c ), Len( c ), Asc( c[ 2 ] )
   n:NodeTypedValue := c
   ? Upper( n:Text )

   x := VTArrayWrapper( VT_I4, { 5, 6 } )
   x[ 1 ] := 9
   o := CreateObject( "Scripting.Dictionary" )
   o:Add( "w", x )
   k := o:Item( "w" )
   ? k:ClassName(), k:vt, k[ 1 ], k[ 2 ]
   ? OleDefaultArg():vt

   x := CreateOleObject( "Scripting.Dictionary" )
   o := TOleAuto():New( x )
   OleReleaseObject( x )
   o:Add( 1, 2 )
   ? o:Count, o:hObj == x
   o:Release()
   Failure( {|| o:Count } )
   // Objects not used any more are released on the way.
   FOR n := 1 TO 1000
      o := CreateObject( "Scripting.Dictionary" )
   NEXT

   RETURN

STATIC PROCEDURE Failure( bCode )

   LOCAL e, c

   BEGIN SEQUENCE WITH {| o | Break( o ) }
      Eval( bCode )
      ? "no error"
   RECOVER USING e
      c := e:SubSystem
      ? iif( Val( c ) > 0, "address", c ), e:SubCode, e:GenCode, e:OsCode, e:Description, e:Operation
   END SEQUENCE

   RETURN

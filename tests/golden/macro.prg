// The macro operator & (xHarbour macro.c, harbour.sly MacroVar/MacroText).

MEMVAR cName, cExpr, nValue, cFun, cPart, cNew, cBlock

PROCEDURE Main()

   LOCAL cLocal := "nValue", b

   PRIVATE cName := "nValue", cExpr := "nValue * 2 + 1"
   PRIVATE nValue := 20, cFun := "Twice", cPart := "Val"

   ? &cName, &cExpr, &( "1 + " + "2" )
   ? &cLocal
   ? &cFun( 21 ), &( "Upper" )( "abc" )
   ? n&cPart.ue

   // Assignment through a macro, also to an array element.
   &cName := 7
   ? nValue
   &cName += 3
   ? nValue
   &cName++
   ? nValue
   PRIVATE aList := { 1, 2, 3 }
   &( "aList[2]" ) := "two"
   ? aList[ 2 ]

   // PRIVATE &cNew creates a variable of the given name.
   cNew := "cCreated"
   PRIVATE &cNew
   cCreated := "created"
   ? &cNew

   // Text in a string: &name is replaced by the value of the memvar (a dot ends the name).
   ? "Hello &cPart.ue and &cName!"
   ? "No macro here: & x, &1"

   // A codeblock with a macro is compiled when it is created (early binding).
   cBlock := "nValue"
   b := {|| &cBlock }
   nValue := 99
   ? Eval( b )
   cBlock := "nValue + 1"
   ? Eval( b ), Eval( {|| &cBlock + 1 } )

   // A macro sees only memvars, not LOCAL.
   ? Type( "cLocal" ), Type( "cName" ), Type( "nValue" ), Type( "{|| 1 }" )
   ? Type( "Upper( 'a' )" ), Type( "Twice( 1 )" ), Type( "NoSuchFunc()" )
   ? Type( "1 +" ), Type( "1 + 'a'" ), Type( "SubStr( 'abc', 2 )" ), Type( "aList" )

   // A macro error: BASE/1449 Syntax error.
   ErrorBlock( {| e | Break( e ) } )
   BEGIN SEQUENCE
      ? &( "1 +" )
   RECOVER USING b
      ? b:GenCode, b:SubCode, b:Operation, b:Description, b:Args[ 1 ]
   END SEQUENCE
   BEGIN SEQUENCE
      ? &nValue
   RECOVER USING b
      ? b:GenCode, b:SubCode, b:Operation, b:Description
   END SEQUENCE

   RETURN

FUNCTION Twice( n )
   RETURN n * 2

// HB_Crypt() and StrPeek() of xHarbour; the output is that of xHarbour.
PROCEDURE Main()
   LOCAL i, t, k, c := ""
   FOR EACH k IN { "a", "ab", "abc", "abcd", "abcdef", "phrase12", "zzzaaa", "a key longer than the text itself, yes really" }
      FOR i := 1 TO 40 STEP 5
         t := Left( "Some text for the test with over 40 characters", i )
         IF i > 0
         ? k, i, StrToHex( HB_Crypt( t, k ) ), HB_Decrypt( HB_Crypt( t, k ), k ) == t
         ENDIF
      NEXT
   NEXT
   ? StrPeek( "abc", 2 ), StrPeek( "abc", 0 ), StrPeek( "abc", 9 ), StrPoke( "abc", 2, 88 ), StrPoke( "abc", 9, 88 ), StrPoke( "abc", 1, 256+65 )
   ? E( {|| StrPeek( 1 ) } )
   ? E( {|| StrPoke( "a", 1 ) } )
   ? 1
   RETURN
FUNCTION E( b )
   LOCAL e, r := "", bOld := ErrorBlock( {| o | Break( o ) } )
   BEGIN SEQUENCE
      r := Eval( b )
   RECOVER USING e
      r := "ERR " + e:SubSystem + "/" + LTrim( Str( e:SubCode ) ) + " " + e:Description + " " + e:Operation + " " + LTrim( Str( e:GenCode ) ) + iif( e:CanRetry, "R", "" ) + iif( e:CanDefault, "D", "" ) + iif( e:CanSubstitute, "S", "" )
      IF ValType( e:Args ) == "A"
         AEval( e:Args, {| a | r += " " + ValType( a ) } )
      ENDIF
   END SEQUENCE
   ErrorBlock( bOld )
   RETURN r

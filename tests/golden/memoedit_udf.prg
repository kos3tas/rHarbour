// MemoEdit(): user function modes and return codes, argument errors.
#include "inkey.ch"
#include "memoedit.ch"

PROCEDURE Main()
   LOCAL c, e, cT := "", i
   FOR i := 1 TO 4
      cT += "Line " + LTrim( Str( i ) ) + " alpha beta gamma delta" + Chr( 13 ) + Chr( 10 )
   NEXT
   Set( 32, .F. )   // no scoreboard: Esc leaves without asking
   KEYBOARD Chr( K_ENTER ) + "ab"
   AEval( { K_F2, K_F3, K_END, Asc( "z" ), K_ESC }, ;
      {| n | hb_KeyPut( n ) } )
   c := MemoEdit( cT, 1, 2, 4, 25, .T., "Udf" )
   ? "same text:", c == cT
   KEYBOARD "xy" + Chr( K_ESC )
   c := MemoEdit( "read only", 1, 2, 4, 25, .F., "Udf" )
   ? "read only:", c
   c := MemoEdit( "shown", 1, 2, 4, 25, .T., .F. )
   ? "logical udf:", c
   ErrorBlock( {| x | Break( x ) } )
   BEGIN SEQUENCE
      MemoEdit( 5 )
   RECOVER USING e
      ? e:Description, e:SubCode, e:Operation
   END SEQUENCE
   BEGIN SEQUENCE
      MemoEdit( "x", 0, 0, 0, 0, "no" )
   RECOVER USING e
      ? e:Description, e:SubCode, e:Operation
   END SEQUENCE
   BEGIN SEQUENCE
      MemoEdit( "x", 5, 5, 2, 2 )
   RECOVER USING e
      ? e:Description, e:SubCode, e:Operation
   END SEQUENCE
RETURN

FUNCTION Udf( nMode, nLine, nCol, oEd )
   LOCAL nKey := LastKey()
   ? "mode", nMode, "line", nLine, "col", nCol, "key", nKey, "changed", oEd:lChanged
   IF nMode == ME_INIT
      IF Count() == 1
         RETURN ME_BOTTOMRIGHT
      ENDIF
   ELSEIF nMode == ME_UNKEY .OR. nMode == ME_UNKEYX
      IF nKey == K_F2
         RETURN ME_WORDRIGHT
      ELSEIF nKey == K_F3
         RETURN K_CTRL_PGUP
      ENDIF
   ENDIF
RETURN ME_DEFAULT

STATIC FUNCTION Count()
   STATIC n := 0
   n++
RETURN n

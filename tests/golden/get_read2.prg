#include "inkey.ch"

MEMVAR GetList

PROCEDURE Main()
   LOCAL nA := 1, nB := 2, cC := "abc", dD := CToD( "" ), nN := 0
   PUBLIC GetList := {}
   SET DATE TO GERMAN

   CLS
   /* SET KEY inside READ, CLEAR GETS, SET CONFIRM, insert toggle, bad date */
   SetKey( K_CTRL_K, {| p, l, v | QOut( "F2", p, v ), GetActive():VarPut( 99 ) } )
   Keys( { K_CTRL_K, K_ENTER, "7", K_INS, "8", K_ENTER, "xy", K_HOME, K_DEL, K_CTRL_W } )
   @ 1, 1 GET nA
   @ 2, 1 GET nB PICTURE "99"
   @ 3, 1 GET cC
   READ
   ? nA, nB, cC, Updated(), Set( _SET_INSERT )
   Set( _SET_INSERT, .F. )
   SetKey( K_CTRL_K, NIL )

   SET CONFIRM ON
   KEYBOARD "123" + Chr( K_ENTER )
   @ 5, 1 GET nN PICTURE "99"
   READ
   ? nN
   SET CONFIRM OFF

   Keys( { "991399", K_ENTER, K_HOME, "01012020", K_ENTER } )
   SET SCOREBOARD OFF
   @ 6, 1 GET dD
   READ
   ? dD

   /* CLEAR GETS from a SET KEY, READ EXIT with Up from first get */
   SetKey( K_CTRL_L, {|| __KillRead() } )
   Keys( { "5", K_CTRL_L } )
   @ 7, 1 GET nA
   @ 8, 1 GET nB
   READ
   ? nA, nB, Len( GetList )
   SetKey( K_CTRL_L, NIL )
   ReadExit( .T. )
   KEYBOARD Chr( K_UP )
   @ 9, 1 GET nA
   READ
   ? "exit", LastKey()
   ReadExit( .F. )
   KEYBOARD Chr( K_UP ) + Chr( K_DOWN ) + Chr( K_DOWN ) + Chr( K_DOWN )
   @ 10, 1 GET nA
   @ 11, 1 GET nB
   READ
   ? "bump", Updated()

   /* Password, message line, caption */
   cC := "secret    "
   KEYBOARD "ab" + Chr( K_ENTER ) + Chr( K_ENTER )
   /* Rows below the stream position: a GET on the row of the last ? line
      would depend on the line end of the system (LF or CR LF). */
   @ 14, 10 GET cC PICTURE "@P" CAPTION "&Pwd" MESSAGE "Type password"
   @ 15, 10 GET nA MESSAGE "A number"
   READ MSG AT 20, 0, 40
   ? cC, nA
   ? GetList == NIL, Len( GetList )
   RETURN

STATIC PROCEDURE Keys( a )
   LOCAL x, n, cAll := ""
   FOR EACH x IN a
      IF ValType( x ) == "C"
         FOR n := 1 TO Len( x )
            cAll += SubStr( x, n, 1 )
         NEXT
      ELSE
         cAll += Chr( x )
      ENDIF
   NEXT
   KEYBOARD cAll
   RETURN

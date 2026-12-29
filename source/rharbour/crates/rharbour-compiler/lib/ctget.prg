/*
 * ctget.prg – GetSecret() of CT in the rHarbour library, written for
 * rHarbour after its documentation.
 */

#include "inkey.ch"
#include "setcurs.ch"

/*
 * GetSecret( cVar, [nRow], [nCol], [lSay], [xPrompt] ) -> cVar
 * Input of a hidden text such as a password: each character shows as
 * "*". Enter, Up, Down, PgUp and PgDn accept it, Esc keeps the original
 * text. The prompt comes before the field and one space; with lSay the
 * field stays on the screen as asterisks. The cursor returns to where it
 * was.
 */
FUNCTION GetSecret( cVar, nRow, nCol, lSay, xPrompt )

   LOCAL nLen, cBuf, nPos := 1, nKey, nCursor, lDone := .F.
   LOCAL nOldRow := Row(), nOldCol := Col()

   IF ! HB_ISSTRING( cVar )
      RETURN cVar
   ENDIF
   IF ! HB_ISNUMERIC( nRow )
      nRow := Row()
   ENDIF
   IF ! HB_ISNUMERIC( nCol )
      nCol := Col()
   ENDIF
   IF xPrompt != NIL
      @ nRow, nCol SAY xPrompt
      nCol := Col() + 1
   ENDIF
   nLen := Len( cVar )
   IF nLen == 0
      RETURN cVar
   ENDIF
   cBuf := cVar
   nCursor := SetCursor( iif( Set( _SET_INSERT ), SC_INSERT, SC_NORMAL ) )

   DO WHILE ! lDone
      SecretShow( cBuf, nRow, nCol, .T. )
      SetPos( nRow, nCol + nPos - 1 )
      nKey := Inkey( 0 )
      DO CASE
      CASE nKey == K_ESC
         cBuf := cVar
         lDone := .T.
      CASE nKey == K_ENTER .OR. nKey == K_UP .OR. nKey == K_DOWN .OR. ;
           nKey == K_PGUP .OR. nKey == K_PGDN .OR. nKey == K_CTRL_W
         lDone := .T.
      CASE nKey == K_LEFT
         nPos := Max( 1, nPos - 1 )
      CASE nKey == K_RIGHT
         nPos := Min( nLen, nPos + 1 )
      CASE nKey == K_HOME
         nPos := 1
      CASE nKey == K_END
         nPos := Min( nLen, Len( RTrim( cBuf ) ) + 1 )
      CASE nKey == K_INS
         Set( _SET_INSERT, ! Set( _SET_INSERT ) )
         SetCursor( iif( Set( _SET_INSERT ), SC_INSERT, SC_NORMAL ) )
      CASE nKey == K_DEL
         cBuf := Left( Stuff( cBuf, nPos, 1, "" ) + Space( 1 ), nLen )
      CASE nKey == K_BS
         IF nPos > 1
            nPos--
            cBuf := Left( Stuff( cBuf, nPos, 1, "" ) + Space( 1 ), nLen )
         ENDIF
      CASE nKey == K_CTRL_Y
         cBuf := Space( nLen )
         nPos := 1
      CASE nKey >= 32 .AND. nKey <= 255
         IF Set( _SET_INSERT )
            cBuf := Left( Stuff( cBuf, nPos, 0, Chr( nKey ) ), nLen )
         ELSE
            cBuf := Stuff( cBuf, nPos, 1, Chr( nKey ) )
         ENDIF
         IF nPos < nLen
            nPos++
         ELSEIF ! Set( _SET_CONFIRM )
            lDone := .T.
         ENDIF
      ENDCASE
   ENDDO

   SetCursor( nCursor )
   IF HB_ISLOGICAL( lSay ) .AND. lSay
      SecretShow( cBuf, nRow, nCol, .F. )
   ELSE
      @ nRow, nCol SAY Space( nLen )
   ENDIF
   SetPos( nOldRow, nOldCol )

RETURN cBuf

/* The field: an asterisk for each character up to the last non-blank. */
STATIC PROCEDURE SecretShow( cBuf, nRow, nCol, lEdit )

   LOCAL nUsed := Len( RTrim( cBuf ) )
   LOCAL cColor := SetColor()

   IF lEdit
      cColor := hb_TokenGet( cColor, 2, "," )
      IF Empty( cColor )
         cColor := "N/W"
      ENDIF
   ENDIF
   @ nRow, nCol SAY PadR( Replicate( "*", nUsed ), Len( cBuf ) ) COLOR cColor

RETURN

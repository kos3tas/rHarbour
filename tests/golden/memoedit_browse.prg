// MemoEdit() without editing: a user function that stuffs Esc to change the
// page. Esc must not reach the function, which would end the browsing.
#include "inkey.ch"
#include "memoedit.ch"

STATIC s_nAction, s_lEsc

PROCEDURE Main()
   LOCAL aPages := { "page one", "page two", "page three" }
   LOCAL aKeys := { K_PGDN, K_PGDN, K_PGUP, K_ESC }
   LOCAL nPage := 1, nStep := 0

   s_nAction := 1
   DO WHILE s_nAction != 0
      IF s_nAction == 2
         nPage := Min( nPage + 1, Len( aPages ) )
      ELSEIF s_nAction == 3
         nPage := Max( nPage - 1, 1 )
      ENDIF
      s_lEsc := .T.
      nStep++
      hb_KeyPut( aKeys[ nStep ] )
      MemoEdit( aPages[ nPage ], 1, 2, 3, 20, .F., "Pager" )
      ? "shown:", aPages[ nPage ], "action", s_nAction, "esc", s_lEsc
      IF s_lEsc
         s_nAction := 0
      ENDIF
   ENDDO
   ? "steps:", nStep
RETURN

FUNCTION Pager( nMode )
   LOCAL nKey := LastKey()
   /* A test has no keyboard: the end of the input reads as a waiting key, so
      the page keys come as ME_UNKEY here, not as ME_IDLE. */
   IF nMode != ME_INIT .AND. ( nKey == K_PGDN .OR. nKey == K_PGUP )
      KEYBOARD Chr( K_ESC )
      s_nAction := iif( nKey == K_PGDN, 2, 3 )
      s_lEsc := .F.
   ELSEIF nMode == ME_UNKEY .AND. nKey == K_ESC
      s_nAction := 0
   ENDIF
RETURN ME_DEFAULT

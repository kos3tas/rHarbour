/* Test helper: appends the screen (text and colour runs) to snap.txt. */
#include "fileio.ch"

PROCEDURE SnapOpen()
   SnapFile( FCreate( "snap.txt" ) )
   RETURN

PROCEDURE Snap( cTitle, nTop, nBottom )
   LOCAL cScr, nRow, nCol, cLine, cAttr, nAttr, nStart, cRuns
   nTop := iif( nTop == NIL, 0, nTop )
   nBottom := iif( nBottom == NIL, MaxRow(), nBottom )
   FWrite( SnapFile(), "== " + cTitle + " (cursor " + LTrim( Str( Row() ) ) + "," + LTrim( Str( Col() ) ) + ")" + Chr( 10 ) )
   FOR nRow := nTop TO nBottom
      cScr := SaveScreen( nRow, 0, nRow, MaxCol() )
      cLine := ""
      cRuns := ""
      nAttr := -1
      FOR nCol := 0 TO MaxCol()
         cLine += SubStr( cScr, nCol * 2 + 1, 1 )
         cAttr := SubStr( cScr, nCol * 2 + 2, 1 )
         IF Asc( cAttr ) != nAttr
            nAttr := Asc( cAttr )
            cRuns += " " + LTrim( Str( nCol ) ) + ":" + LTrim( Str( nAttr ) )
         ENDIF
      NEXT
      FWrite( SnapFile(), RTrim( cLine ) + Chr( 10 ) + "  @" + cRuns + Chr( 10 ) )
   NEXT
   RETURN

PROCEDURE SnapClose()
   LOCAL cText
   FClose( SnapFile() )
   IF ! Empty( GetEnv( "KEEPSNAP" ) )
      RETURN
   ENDIF
   cText := MemoRead( "snap.txt" )
   FErase( "snap.txt" )
   CLS
   OutStd( cText )
   RETURN

FUNCTION SnapFile( nNew )
   STATIC s_nFile := -1
   IF nNew != NIL
      s_nFile := nNew
   ENDIF
   RETURN s_nFile

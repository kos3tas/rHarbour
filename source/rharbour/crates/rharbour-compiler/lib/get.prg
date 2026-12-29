/*
 * get.prg – the Get class (part of the rHarbour library) and GetNew().
 *
 * Written for rHarbour after the documented and observed behavior of the
 * Get class of Clipper 5.x and xHarbour (source/rtl/tget.prg): the edit
 * buffer is the value formatted by Transform() with the picture; the
 * template characters of the mask mark the editable positions.
 *
 * Not supported: the @L function (numbers typed from the right) and the
 * timestamp type.
 */
/*
 * SPDX-License-Identifier: GPL-2.0-or-later
 *
 * Parts of this file come from xHarbour (source/rtl/tget.prg) and were
 * changed for rHarbour in 2026:
 *
 * Copyright 1999 Ignacio Ortiz de Zuniga <ignacio@fivetech.com>
 *
 * They keep the license of xHarbour: the GNU GPL version 2 or any later
 * version, with the special exception of the Harbour Project. See the
 * files LICENSE, LICENSE-EXCEPTION and NOTICE.md.
 */

#include "hbclass.ch"
#include "color.ch"
#include "setcurs.ch"
#include "getexit.ch"

#define CLR_GET_UNSELECTED  0
#define CLR_GET_ENHANCED    1
#define CLR_GET_CAPTION     2
#define CLR_GET_ACCEL       3

/* HitTest() results (button.ch). */
#define HIT_NOWHERE         0
#define HIT_CLIENT          -2049

CREATE CLASS Get

   EXPORTED:

   VAR BadDate
   VAR Block
   VAR Buffer
   VAR Cargo
   VAR Changed
   VAR Clear
   VAR Col
   VAR DecPos
   VAR ExitState
   VAR HasFocus
   VAR Minus
   VAR Name
   VAR Original
   VAR Pos
   VAR PostBlock
   VAR PreBlock
   VAR Reader
   VAR Rejected
   VAR Row
   VAR SubScript
   VAR Type
   VAR TypeOut

   VAR Control
   VAR Message
   VAR Caption
   VAR nLastExitState
   VAR CapRow
   VAR CapCol

   METHOD New( nRow, nCol, bVarBlock, cVarName, cPicture, cColorSpec )

   METHOD Assign()
   ACCESS ColorSpec INLINE ::cColorSpec
   ASSIGN ColorSpec( cColorSpec ) INLINE ::SetColorSpec( cColorSpec )
   ACCESS Picture INLINE ::cOrigPicture
   ASSIGN Picture( cPicture ) INLINE ::SetPicture( cPicture )

   METHOD Display( lForced )
   METHOD ColorDisp( cColorSpec ) INLINE ::ColorSpec := cColorSpec, ::Display(), Self
   METHOD KillFocus()
   METHOD Reset()
   METHOD SetFocus()
   METHOD Undo()
   METHOD UnTransform( cBuffer )
   METHOD UpdateBuffer()
   METHOD VarGet()
   METHOD VarPut( xValue, lReformat )

   METHOD End()
   METHOD Home()
   MESSAGE Left( lDisplay ) METHOD GoLeft( lDisplay )
   MESSAGE Right( lDisplay ) METHOD GoRight( lDisplay )
   METHOD ToDecPos()
   METHOD WordLeft()
   METHOD WordRight()

   METHOD BackSpace( lDisplay )
   MESSAGE Delete( lDisplay ) METHOD DelChar( lDisplay )
   METHOD DelEnd()
   METHOD DelLeft()
   METHOD DelRight()
   METHOD DelWordLeft()
   METHOD DelWordRight()

   METHOD Insert( cChar )
   METHOD OverStrike( cChar )

   METHOD HitTest( nRow, nCol )

   ACCESS NToL INLINE .F.
   METHOD NumToLeft() INLINE Self

   PROTECTED:

   VAR cColorSpec
   VAR cPicture
   VAR cOrigPicture

   METHOD SetColorSpec( cColorSpec )
   METHOD SetPicture( cPicture )
   METHOD PutMask( xValue, lEdit )
   METHOD HasScroll() INLINE ::nDispLen != ::nMaxLen
   ACCESS PassWord INLINE ::lPassword

   HIDDEN:

   VAR cPicMask
   VAR cPicFunc
   VAR nMaxLen
   VAR lEdit
   VAR lDecRev
   VAR lPicComplex
   VAR nDispLen
   VAR nDispPos
   VAR nOldPos
   VAR lCleanZero
   VAR cDelimit
   VAR nMaxEdit
   VAR lMinusPrinted
   VAR xVarGet
   VAR lDispLen INIT .F.
   VAR lUndo INIT .F.
   VAR lLeftJust INIT .F.
   VAR lDispLenChanged INIT .F.
   VAR nDispLenReduce INIT 0
   VAR lPassword INIT .F.
   VAR cPasswordChar INIT "*"
   VAR nPasswordLen INIT 0
   VAR lForceCentury
   VAR lCentury INIT __SetCentury()
   VAR lDecPos INIT .F.

   METHOD ParsePict( cPicture )
   METHOD DeleteAll()
   METHOD IsEditable( nPos )
   METHOD Input( cChar )
   METHOD FirstEditable()
   METHOD LastEditable()
   METHOD DateBuffer( lCentury )

ENDCLASS

METHOD New( nRow, nCol, bVarBlock, cVarName, cPicture, cColorSpec ) CLASS Get

   IF nRow == NIL
      nRow := Row()
   ENDIF
   IF nCol == NIL
      nCol := Col()
   ENDIF
   IF cVarName == NIL
      cVarName := ""
   ENDIF
   IF bVarBlock == NIL .AND. ValType( cVarName ) == "C"
      bVarBlock := MemVarBlock( cVarName )
   ENDIF
   IF cPicture == NIL
      cPicture := ""
   ENDIF
   IF cColorSpec == NIL
      cColorSpec := GetColors( cColorSpec )
   ENDIF

   ::HasFocus := .F.
   ::lEdit := .F.
   ::BadDate := .F.
   ::Changed := .F.
   ::Clear := .F.
   ::lCleanZero := .F.
   ::lMinusPrinted := .F.
   ::Minus := .F.
   ::Rejected := .F.
   ::TypeOut := .F.
   ::nLastExitState := 0
   ::nOldPos := 0
   ::nDispPos := 1

   ::Block := bVarBlock
   ::Col := nCol
   ::Row := nRow
   ::ColorSpec := cColorSpec
   ::Picture := cPicture
   ::cOrigPicture := cPicture
   ::Name := cVarName
   ::cDelimit := iif( Set( _SET_DELIMITERS ), Set( _SET_DELIMCHARS ), NIL )

   /* The type must be known from the start. */
   ::VarGet()

   ::CapRow := 0
   ::Caption := ""

   RETURN Self

/* Splits the picture into the function part (cPicFunc, upper case, with
   the flags handled here removed) and the template (cPicMask), and builds
   a default template from the value when there is none. */
METHOD ParsePict( cPicture ) CLASS Get

   LOCAL nAt, n, cDigits := "", cMask, c, nLen, nDec, cNum

   nAt := At( "@", cPicture )
   IF nAt > 0
      IF nAt > 1
         cPicture := SubStr( cPicture, nAt )
         ::cPicture := cPicture
      ENDIF

      nAt := At( " ", cPicture )
      IF nAt == 0
         ::cPicFunc := Upper( cPicture )
         ::cPicMask := ""
      ELSE
         ::cPicFunc := Upper( Left( cPicture, nAt - 1 ) )
         ::cPicMask := SubStr( cPicture, nAt + 1 )
      ENDIF

      /* @P: password, shown with the character after P (default "*"). */
      nAt := At( "P", ::cPicFunc )
      IF nAt > 0 .AND. ::Type == "C"
         ::lPassword := .T.
         ::nPasswordLen := Len( RTrim( ::xVarGet ) )
         IF Len( ::cPicFunc ) > nAt .AND. ! Empty( SubStr( ::cPicFunc, nAt + 1, 1 ) )
            ::cPasswordChar := SubStr( ::cPicFunc, nAt + 1, 1 )
         ENDIF
      ENDIF

      IF "D" $ ::cPicFunc
         ::cPicMask := DateMask()
      ENDIF

      /* @S<n>: scroll in a window of n columns. */
      nAt := At( "S", ::cPicFunc )
      IF nAt > 0
         FOR n := nAt + 1 TO Len( ::cPicFunc )
            IF ! IsDigit( SubStr( ::cPicFunc, n, 1 ) )
               EXIT
            ENDIF
            cDigits += SubStr( ::cPicFunc, n, 1 )
         NEXT
         IF Val( cDigits ) > 0
            ::nDispLen := Val( cDigits )
            ::lDispLen := .T.
         ELSE
            ::lDispLen := .F.
         ENDIF
         ::cPicFunc := Left( ::cPicFunc, nAt - 1 ) + SubStr( ::cPicFunc, n )
      ELSE
         ::lDispLen := .F.
      ENDIF

      /* @Z: zero shown as blanks, applied only without focus. */
      IF ! ::lCleanZero
         ::lCleanZero := "Z" $ ::cPicFunc
      ENDIF
      IF ::lCleanZero
         ::cPicFunc := StrTran( ::cPicFunc, "Z", "" )
         ::cPicture := StrTran( ::cPicture, "Z", "" )
      ENDIF

      /* @B: number left-justified, applied only without focus. */
      IF ! ::lLeftJust
         ::lLeftJust := "B" $ ::cPicFunc
      ENDIF
      IF ::lLeftJust
         ::cPicFunc := StrTran( ::cPicFunc, "B", "" )
         ::cPicture := StrTran( ::cPicture, "B", "" )
      ENDIF

      IF "L" $ ::cPicFunc
         ::cPicFunc := StrTran( ::cPicFunc, "L", "" )
         ::cPicture := StrTran( ::cPicture, "L", "" )
      ENDIF

      /* @4 / @2: date with or without the century. */
      IF "4" $ ::cPicFunc .AND. ! ::lCentury
         ::lForceCentury := .T.
      ELSEIF "2" $ ::cPicFunc .AND. ::lCentury
         ::lForceCentury := .F.
      ELSE
         ::lForceCentury := NIL
      ENDIF
      IF ::lForceCentury != NIL
         ::cPicFunc := StrTran( StrTran( ::cPicFunc, "4", "" ), "2", "" )
         ::cPicture := StrTran( StrTran( ::cPicture, "4", "" ), "2", "" )
      ENDIF

      IF ::cPicFunc == "@"
         ::cPicFunc := ""
      ENDIF
      IF ::cPicture == "@"
         ::cPicture := ""
      ENDIF
   ELSE
      ::cPicFunc := ""
      ::cPicMask := cPicture
      ::lCleanZero := .F.
      ::lDispLen := .F.
   ENDIF

   /* A date always uses the template of SET DATE. */
   IF ::Type == "D"
      ::cPicMask := ""
   ENDIF

   ::lDecRev := "," $ Transform( 1.1, "9.9" )

   IF Empty( ::cPicMask ) .AND. ! Empty( ::Type )
      DO CASE
      CASE ::Type == "D"
         IF ::lForceCentury != NIL
            __SetCentury( ::lForceCentury )
         ENDIF
         ::cPicMask := DateMask()
         IF ::lForceCentury != NIL
            __SetCentury( ::lCentury )
         ENDIF

      CASE ::Type == "N"
         IF ::xVarGet == NIL
            ::xVarGet := 0
         ENDIF
         IF ::nMaxLen != NIL .AND. ::DecPos != NIL
            nLen := ::nMaxLen - iif( ::lDispLenChanged, ::nDispLenReduce, 0 )
            IF ::DecPos < nLen .AND. ::DecPos > 0
               cNum := Str( ::xVarGet, nLen, nLen - ::DecPos )
            ELSE
               cNum := Str( ::xVarGet, nLen, 0 )
            ENDIF
         ELSE
            cNum := Str( ::xVarGet )
         ENDIF
         IF ::xVarGet < 0
            nDec := Len( cNum ) - RAt( ".", cNum )
            IF nDec >= Len( cNum )
               nDec := 0
            ENDIF
            nLen := iif( ::xVarGet < -99999999.99, 10 + iif( nDec > 0, 1, 0 ) + nDec, Len( cNum ) )
            cNum := Str( ::xVarGet, nLen, nDec )
         ENDIF
         nAt := At( iif( ::lDecRev, ",", "." ), cNum )
         IF nAt > 0
            ::cPicMask := Replicate( "9", nAt - 1 ) + iif( ::lDecRev, ",", "." )
            ::cPicMask += Replicate( "9", Len( cNum ) - Len( ::cPicMask ) )
         ELSE
            ::cPicMask := Replicate( "9", Len( cNum ) )
         ENDIF

      CASE ::Type == "C"
         IF ::cPicFunc == "@9"
            ::cPicMask := Replicate( "9", Len( ::VarGet() ) )
            ::cPicFunc := ""
         ENDIF
      ENDCASE
   ENDIF

   /* A template with characters other than !ANX9# has fixed positions. */
   ::lPicComplex := .F.
   cMask := ""
   FOR n := 1 TO Len( ::cPicMask )
      c := SubStr( ::cPicMask, n, 1 )
      IF c == "a" .OR. c == "n"
         c := Upper( c )
      ELSEIF ! c $ "!ANX9#"
         ::lPicComplex := .T.
         cMask += SubStr( ::cPicMask, n )
         EXIT
      ENDIF
      cMask += c
   NEXT
   ::cPicMask := cMask

   IF ::Type == "N"
      ::DecPos := At( iif( ::lDecRev .OR. "E" $ ::cPicFunc, ",", "." ), ;
         Transform( 1, iif( Empty( ::cPicFunc ), "", ::cPicFunc + " " ) + ::cPicMask ) )
      IF ::DecPos == 0
         ::DecPos := iif( ::Buffer == NIL, NIL, Len( ::Buffer ) + 1 )
      ENDIF
   ELSE
      ::DecPos := NIL
      IF ::Type == "L"
         ::cPicMask := Upper( ::cPicMask )
      ELSEIF ::Type == "C"
         cMask := ""
         FOR n := 1 TO Len( ::cPicMask )
            c := SubStr( ::cPicMask, n, 1 )
            cMask += iif( c $ "alnxy", Upper( c ), c )
         NEXT
         ::cPicMask := cMask
      ENDIF
   ENDIF

   RETURN ::cPicFunc + " " + ::cPicMask

METHOD Assign() CLASS Get

   IF ::HasFocus
      ::VarPut( ::UnTransform(), .F. )
   ENDIF

   RETURN Self

METHOD UpdateBuffer() CLASS Get

   IF ::HasFocus
      ::Buffer := ::PutMask( ::VarGet() )
      ::Display()
   ENDIF

   RETURN Self

METHOD Display( lForced ) CLASS Get

   LOCAL nOldCursor := SetCursor( SC_NONE )
   LOCAL cBuffer, cShow, cCaption, nAt, nCol, nShift := 0, nReduce := 0
   LOCAL cColor, cClrCap, cClrAcc

   IF lForced == NIL
      lForced := .T.
   ENDIF

   cClrCap := hb_ColorIndex( ::ColorSpec, CLR_GET_CAPTION )
   IF Empty( cClrCap )
      cClrCap := hb_ColorIndex( SetColor(), CLR_STANDARD )
   ENDIF
   cClrAcc := hb_ColorIndex( ::ColorSpec, CLR_GET_ACCEL )
   IF Empty( cClrAcc )
      cClrAcc := hb_ColorIndex( SetColor(), CLR_BACKGROUND )
   ENDIF

   IF ::Buffer == NIL
      cBuffer := ::VarGet()
      ::Picture := ::cOrigPicture
      cBuffer := ::PutMask( cBuffer, .F. )
   ELSE
      cBuffer := ::Buffer
   ENDIF

   IF ::lPassword .AND. ::Type == "C"
      cBuffer := Replicate( ::cPasswordChar, Min( ::nPasswordLen, Len( cBuffer ) ) ) + ;
         SubStr( cBuffer, ::nPasswordLen + 1 )
   ENDIF

   /* A minus typed into a number is shown in front of its digits. */
   IF ::Type == "N" .AND. ! ::lMinusPrinted .AND. ::DecPos != NIL .AND. ::Minus
      cBuffer := PadL( StrTran( cBuffer, "-", "" ), Len( cBuffer ) )
      IF ::DecPos > 0 .AND. ::DecPos < Len( cBuffer )
         cBuffer := PadL( "-" + LTrim( Left( cBuffer, ::DecPos - 1 ) ) + "." + ;
            SubStr( cBuffer, ::DecPos + 1 ), Len( cBuffer ) )
      ELSE
         cBuffer := PadL( "-" + LTrim( cBuffer ), Len( cBuffer ) )
      ENDIF
   ENDIF

   IF ::HasScroll() .AND. ::Pos != NIL
      IF ::nDispLen > 8
         ::nDispPos := Max( 1, Min( ::Pos - ::nDispLen + 4, ::nMaxLen - ::nDispLen + 1 ) )
      ELSE
         ::nDispPos := Max( 1, Min( ::Pos - Int( ::nDispLen / 2 ), ::nMaxLen - ::nDispLen + 1 ) )
      ENDIF
   ENDIF

   IF cBuffer != NIL .AND. ( lForced .OR. ::nDispPos != ::nOldPos )
      IF ::HasScroll() .AND. ! ::HasFocus
         cShow := Left( cBuffer, ::nDispLen )
      ELSE
         cShow := SubStr( cBuffer, ::nDispPos, ::nDispLen )
      ENDIF
      IF Len( cShow ) < ::nDispLen
         cShow := PadR( cShow, Min( ::nDispLen, ::nMaxLen ) )
      ENDIF

      IF ::Type == "N" .AND. ::lLeftJust .AND. ! ::HasFocus
         cShow := PadR( LTrim( cShow ), ::nDispLen )
      ENDIF

      /* After an edit, DB/CR and parentheses shorten the field. */
      IF ::Type == "N" .AND. ! ::lDispLenChanged .AND. ! ::HasFocus .AND. ;
            ::Changed .AND. ! ::Rejected .AND. ::ExitState != NIL .AND. ;
            ::ExitState > GE_NOEXIT .AND. ::ExitState != GE_ESCAPE
         IF ( "X" $ ::cPicFunc .AND. ::UnTransform( cBuffer ) >= 0 ) .OR. ;
               ( "C" $ ::cPicFunc .AND. ::UnTransform( cBuffer ) <= 0 )
            nReduce := 3
         ENDIF
         IF "(" $ ::cPicFunc .OR. ( ")" $ ::cPicFunc .AND. ::UnTransform( cBuffer ) >= 0 )
            IF ")" $ ::cPicFunc
               cShow := StrTran( StrTran( cShow, "(", " " ), ")", " " )
            ENDIF
            nReduce := 1
         ENDIF
      ENDIF

      IF ValType( ::Control ) != "O"
         nShift := iif( ::cDelimit == NIL, 0, 1 )
         cColor := hb_ColorIndex( ::ColorSpec, iif( ::HasFocus, CLR_GET_ENHANCED, CLR_GET_UNSELECTED ) )
         DispOutAt( ::Row, ::Col + nShift, cShow, cColor )
         IF nReduce > 0
            DispOutAt( ::Row, ::Col + nShift + ::nDispLen, Space( nReduce ), hb_ColorIndex( ::ColorSpec, 4 ) )
         ENDIF
         IF ::cDelimit != NIL
            DispOutAt( ::Row, ::Col, Left( ::cDelimit, 1 ), cColor )
            DispOutAt( ::Row, ::Col + ::nDispLen + 1, SubStr( ::cDelimit, 2, 1 ), cColor )
         ENDIF
      ENDIF
   ENDIF

   IF ValType( ::Control ) != "O" .AND. ! Empty( ::Caption )
      cCaption := StrTran( ::Caption, "&", "" )
      DispOutAt( ::Row, ::Col - Len( cCaption ) - 1, cCaption, cClrCap )
      nAt := At( "&", ::Caption )
      IF nAt > 0
         DispOutAt( ::Row, ::Col - Len( cCaption ) - 2 + nAt, SubStr( cCaption, nAt, 1 ), cClrAcc )
      ENDIF
   ENDIF

   ::nOldPos := ::nDispPos

   IF ::Pos != NIL
      nCol := ::Col + ::Pos - ::nDispPos + iif( ::cDelimit == NIL, 0, 1 )
      /* A point typed into a number without decimals. */
      IF ::Type == "N" .AND. ::HasFocus .AND. ( ::DecPos == NIL .OR. ::DecPos > ::nMaxLen ) .AND. ;
            ( LastKey() == Asc( "," ) .OR. LastKey() == Asc( "." ) )
         nCol := ::Col + ::nMaxLen - 1
         IF ::Col > 0 .AND. nCol < ::nMaxLen
            ::Left( .F. )
         ENDIF
      ENDIF
      SetPos( ::Row, nCol )
   ENDIF

   SetCursor( nOldCursor )

   RETURN Self

METHOD End() CLASS Get

   LOCAL nLast, nPos, n

   IF ::HasFocus != NIL .AND. ::HasFocus
      /* Past the typed text: to the last position. */
      IF ::Pos > ::FirstEditable() .AND. ::IsEditable( ::Pos ) .AND. ::Pos < ::nMaxEdit .AND. ;
            Empty( SubStr( ::Buffer, ::Pos, 1 ) )
         ::Pos := ::nMaxEdit
         ::TypeOut := .F.
         ::Clear := .F.
         ::Display( .F. )
         RETURN Self
      ENDIF

      nLast := Min( Len( RTrim( ::Buffer ) ) + 1, ::nMaxEdit )
      nPos := iif( ::Pos != nLast, nLast, ::nMaxEdit )

      FOR n := nPos TO ::FirstEditable() STEP -1
         IF ::IsEditable( n ) .AND. ! Empty( SubStr( ::Buffer, n, 1 ) )
            n++
            DO WHILE ! ::IsEditable( n ) .AND. n < ::nMaxEdit
               n++
            ENDDO
            ::Pos := Min( n, ::nMaxEdit )
            EXIT
         ENDIF
      NEXT

      IF ::Pos == ::FirstEditable()
         ::Pos := ::nMaxEdit
      ENDIF

      ::TypeOut := .F.
      ::Clear := .F.
      ::Display( .F. )
   ENDIF

   RETURN Self

METHOD Home() CLASS Get

   IF ::HasFocus
      ::Pos := ::FirstEditable()
      ::TypeOut := .F.
      ::Clear := .F.
      ::Display( .F. )
   ENDIF

   RETURN Self

METHOD Reset() CLASS Get

   IF ::HasFocus
      ::Buffer := ::PutMask( ::VarGet(), .F. )
      ::Pos := ::FirstEditable()
      ::TypeOut := .F.
   ENDIF

   RETURN Self

METHOD Undo() CLASS Get

   IF ::HasFocus
      IF ::Type == "N" .AND. ::Original != NIL .AND. ::Original >= 0
         ::Minus := .F.
      ENDIF
      IF ::lPassword
         ::DeleteAll()
      ENDIF
      ::VarPut( ::Original, .T. )
      ::Pos := ::FirstEditable()
      ::UpdateBuffer()
      ::lUndo := .T.
   ENDIF

   RETURN Self

METHOD SetFocus() CLASS Get

   LOCAL xValue

   IF ! ::HasFocus
      xValue := ::VarGet()

      ::HasFocus := .T.
      ::Rejected := .F.
      ::TypeOut := .F.
      ::lUndo := .F.

      ::Original := xValue
      ::Type := ValType( xValue )
      ::Picture := ::cOrigPicture
      ::Buffer := ::PutMask( xValue, .F. )
      ::Changed := .F.
      ::Clear := "K" $ ::cPicFunc .OR. ::Type == "N"
      ::lEdit := .F.
      ::Pos := ::FirstEditable()
      IF ::Pos == 0
         ::TypeOut := .T.
      ENDIF

      IF ::Type == "N"
         ::DecPos := At( iif( ::lDecRev .OR. "E" $ ::cPicFunc, ",", "." ), ::Buffer )
         IF ::DecPos == 0
            ::DecPos := iif( ::Buffer == NIL, NIL, Len( ::Buffer ) + 1 )
         ENDIF
         ::lMinusPrinted := xValue < 0
         ::Minus := .F.
      ELSE
         ::DecPos := NIL
         ::lMinusPrinted := .F.
         ::Minus := .F.
      ENDIF

      ::BadDate := ::Type == "D" .AND. IsBadDate( ::Buffer, ::cPicFunc )

      IF ::Buffer != NIL
         IF ::nDispLen == NIL .OR. ! ::lDispLen
            ::nDispLen := ::nMaxLen
         ENDIF
         ::Display( .T. )
      ELSE
         ::Display()
      ENDIF
   ELSE
      ::Display()
   ENDIF

   RETURN Self

METHOD KillFocus() CLASS Get

   IF ::lEdit
      ::Assign()
   ENDIF

   ::HasFocus := .F.
   ::Buffer := NIL
   ::Original := NIL
   ::Pos := NIL

   ::Display()
   ::xVarGet := NIL
   ::TypeOut := .F.

   RETURN Self

METHOD VarPut( xValue, lReformat ) CLASS Get

   LOCAL aTarget, n

   IF lReformat == NIL
      lReformat := .T.
   ENDIF

   IF ::Block != NIL .AND. xValue != NIL
      IF ::SubScript == NIL
         Eval( ::Block, xValue )
      ELSE
         aTarget := Eval( ::Block )
         FOR n := 1 TO Len( ::SubScript ) - 1
            aTarget := aTarget[ ::SubScript[ n ] ]
         NEXT
         aTarget[ ::SubScript[ n ] ] := xValue
      ENDIF

      IF lReformat
         IF ! ::HasFocus
            ::Original := xValue
         ENDIF
         ::Type := ValType( xValue )
         ::xVarGet := xValue
         ::lEdit := .F.
         ::Picture := ::cOrigPicture
      ENDIF
   ENDIF

   RETURN xValue

METHOD VarGet() CLASS Get

   LOCAL xValue, aSource, n, cText, nLen, nDec, cMask, nLast

   IF ValType( ::Block ) != "B"
      ::xVarGet := NIL
      ::Type := "U"
      RETURN NIL
   ENDIF

   IF ::SubScript == NIL
      xValue := Eval( ::Block )
   ELSE
      aSource := Eval( ::Block )
      FOR n := 1 TO Len( ::SubScript ) - 1
         aSource := aSource[ ::SubScript[ n ] ]
      NEXT
      xValue := aSource[ ::SubScript[ n ] ]
   ENDIF

   ::Type := ValType( xValue )

   /* While editing, a number is rounded to the decimals of the template. */
   IF ::HasFocus .AND. ::Type == "N" .AND. ::nMaxLen != NIL .AND. ;
         ::DecPos != NIL .AND. ::DecPos > 0 .AND. ::DecPos < ::nMaxLen
      IF ! Empty( ::cPicMask )
         cMask := ::cPicMask
      ELSEIF ! Empty( ::cPicture )
         cMask := ::cPicture
      ENDIF
      IF cMask != NIL
         nLast := RAt( "9", cMask )
         IF nLast == 0
            nLast := RAt( "N", cMask )
            IF nLast == 0
               nLast := RAt( "#", cMask )
            ENDIF
         ENDIF
         cMask := Left( cMask, nLast )
         nLen := Min( NumericPlaces( cMask ) + 1 + iif( ::Minus, 1, 0 ), Len( cMask ) )
         nDec := Len( cMask ) - RAt( ".", cMask )
         IF nDec >= nLen
            nDec := 0
         ENDIF
      ELSE
         cText := Str( xValue )
         nDec := Len( cText ) - RAt( ".", cText )
         IF nDec >= Len( cText )
            nDec := 0
         ENDIF
         nLen := 10 + iif( nDec > 0, 1, 0 ) + nDec
      ENDIF
      cText := Str( xValue, nLen, nDec )
      IF Empty( Left( cText, ::DecPos - 1 ) )
         cText := Stuff( cText, ::DecPos - 1, 1, "0" )
      ENDIF
      IF Len( cText ) > ::DecPos .AND. Empty( SubStr( cText, ::DecPos + 1 ) )
         cText := Stuff( cText, ::DecPos + 1, ::nMaxLen - ::DecPos, Replicate( "0", ::nMaxLen - ::DecPos ) )
      ENDIF
      xValue := Val( cText )
      IF xValue == 0
         ::Minus := .F.
      ENDIF
   ENDIF

   ::xVarGet := xValue

   RETURN xValue

/* The value of an edit buffer (default: Buffer). */
METHOD UnTransform( cBuffer ) CLASS Get

   LOCAL xValue, n, c, cDrop := "", nPad := 0, nFirst, nLast

   IF cBuffer == NIL
      cBuffer := ::Buffer
   ENDIF
   IF cBuffer == NIL
      RETURN NIL
   ENDIF

   DO CASE
   CASE ::Type == "C"
      IF "R" $ ::cPicFunc
         FOR n := 1 TO Len( ::cPicMask )
            cDrop += iif( SubStr( ::cPicMask, n, 1 ) $ "ANX9#!", " ", "X" )
         NEXT
         cBuffer := DropMarked( cBuffer, cDrop )
         cBuffer += SubStr( ::xVarGet, Len( cBuffer ) + 1 )
      ELSE
         cBuffer += SubStr( ::xVarGet, ::nMaxLen + 1 )
      ENDIF
      xValue := cBuffer

   CASE ::Type == "N"
      IF "X" $ ::cPicFunc .AND. Right( cBuffer, 2 ) == "DB"
         ::Minus := .T.
      ENDIF
      IF ! ::Minus
         FOR n := 1 TO ::nMaxLen
            c := SubStr( cBuffer, n, 1 )
            IF ::IsEditable( n ) .AND. IsDigit( c )
               EXIT
            ENDIF
            IF c $ "-(" .AND. c != SubStr( ::cPicMask, n, 1 )
               ::Minus := .T.
               EXIT
            ENDIF
         NEXT
      ENDIF

      /* A missing decimal point is put back. */
      IF ::DecPos < Len( cBuffer ) .AND. Empty( SubStr( cBuffer, ::DecPos, 1 ) ) .AND. ;
            iif( ::lDecRev, ",", "." ) $ ::cPicture
         cBuffer := Stuff( cBuffer, ::DecPos, 1, iif( "E" $ ::cPicFunc .OR. ::lDecRev, ",", "." ) )
      ENDIF

      nFirst := ::FirstEditable()
      nLast := ::LastEditable()
      cBuffer := Space( nFirst - 1 ) + SubStr( cBuffer, nFirst, nLast - nFirst + 1 )

      IF "D" $ ::cPicFunc
         FOR n := nFirst TO nLast
            cDrop += iif( ::IsEditable( n ), " ", "X" )
         NEXT
      ELSE
         IF "E" $ ::cPicFunc .OR. ::lDecRev
            cBuffer := Left( cBuffer, nFirst - 1 ) + ;
               StrTran( StrTran( SubStr( cBuffer, nFirst, nLast - nFirst + 1 ), ".", " " ), ",", "." ) + ;
               SubStr( cBuffer, nLast + 1 )
         ELSEIF "R" $ ::cPicFunc
            cBuffer := Left( cBuffer, nFirst - 1 ) + ;
               StrTran( SubStr( cBuffer, nFirst, nLast - nFirst + 1 ), ",", " " ) + ;
               SubStr( cBuffer, nLast + 1 )
         ENDIF
         FOR n := 1 TO Len( cBuffer )
            IF ::IsEditable( n ) .OR. SubStr( cBuffer, n, 1 ) == "."
               cDrop += " "
               nPad++
            ELSE
               cDrop += "X"
            ENDIF
         NEXT
      ENDIF

      cBuffer := DropMarked( cBuffer, cDrop )
      FOR EACH c IN { "$", "*", "-", "(", ")" }
         cBuffer := StrTran( cBuffer, c, " " )
      NEXT
      cBuffer := PadL( StrTran( cBuffer, " ", "" ), nPad )

      IF Empty( ::cPicture ) .AND. Empty( StrTran( cBuffer, ".", "" ) )
         cBuffer := PadL( "0." + Replicate( "0", ::nMaxLen - ::DecPos ), ::nMaxLen )
      ENDIF
      xValue := iif( ::Minus, -Val( cBuffer ), Val( cBuffer ) )

   CASE ::Type == "L"
      cBuffer := Upper( cBuffer )
      xValue := "T" $ cBuffer .OR. "Y" $ cBuffer

   CASE ::Type == "D"
      IF ::lForceCentury != NIL
         __SetCentury( ::lForceCentury )
      ENDIF
      IF "E" $ ::cPicFunc
         cBuffer := SwapDayMonth( cBuffer )
      ENDIF
      xValue := CToD( cBuffer )
      IF ::lForceCentury != NIL
         __SetCentury( ::lCentury )
      ENDIF
   ENDCASE

   RETURN xValue

METHOD OverStrike( cChar ) CLASS Get

   IF ::Type == "N" .AND. ! ::lEdit .AND. ::Clear
      ::Pos := ::FirstEditable()
   ENDIF
   IF ::Pos > ::nMaxEdit
      ::Rejected := .T.
      RETURN Self
   ENDIF

   cChar := ::Input( cChar )
   IF cChar == ""
      ::Rejected := .T.
      RETURN Self
   ENDIF
   ::Rejected := .F.

   IF ::lUndo .OR. ( ::Clear .AND. ::Pos == ::FirstEditable() ) .OR. ;
         ( ::lPassword .AND. ::nPasswordLen > ::Pos )
      ::DeleteAll()
      ::Clear := .F.
      ::lEdit := .F.
   ENDIF
   ::lEdit := .T.

   IF ::Pos == 0
      ::Pos := 1
   ENDIF
   DO WHILE ! ::IsEditable( ::Pos ) .AND. ::Pos <= ::nMaxEdit
      ::Pos++
   ENDDO
   IF ::Pos > ::nMaxEdit
      ::Pos := ::FirstEditable()
   ENDIF

   ::Buffer := Left( ::Buffer, ::Pos - 1 ) + cChar + SubStr( ::Buffer, ::Pos + 1 )
   ::Changed := .T.
   ::Right( .F. )
   IF ::lPassword
      ::nPasswordLen := Min( ::nPasswordLen + 1, ::nMaxLen )
   ENDIF
   ::BadDate := ::Type == "D" .AND. IsBadDate( ::Buffer, ::cPicFunc )
   ::Display()

   RETURN Self

METHOD Insert( cChar ) CLASS Get

   LOCAL n, nEnd := ::nMaxEdit

   IF ::Type == "N" .AND. ! ::lEdit .AND. ::Clear
      ::Pos := ::FirstEditable()
   ENDIF
   IF ::Pos > ::nMaxEdit
      ::Rejected := .T.
      RETURN Self
   ENDIF

   cChar := ::Input( cChar )
   IF cChar == ""
      ::Rejected := .T.
      RETURN Self
   ENDIF
   ::Rejected := .F.

   IF ::lUndo .OR. ( ::Clear .AND. ::Pos == ::FirstEditable() ) .OR. ;
         ( ::lPassword .AND. ::nPasswordLen > ::Pos )
      ::DeleteAll()
      ::Clear := .F.
      ::lEdit := .F.
   ENDIF
   ::lEdit := .T.

   IF ::Pos == 0
      ::Pos := 1
   ENDIF
   DO WHILE ! ::IsEditable( ::Pos ) .AND. ::Pos <= ::nMaxEdit
      ::Pos++
   ENDDO
   IF ::Pos > ::nMaxEdit
      ::Pos := ::FirstEditable()
   ENDIF

   IF ::lPicComplex
      /* Shift only up to the next fixed character of the template. */
      FOR n := ::Pos TO nEnd
         IF ! ::IsEditable( n )
            EXIT
         ENDIF
      NEXT
      nEnd := n
      ::Buffer := Left( Left( ::Buffer, ::Pos - 1 ) + cChar + ;
         SubStr( ::Buffer, ::Pos, nEnd - 1 - ::Pos ) + SubStr( ::Buffer, nEnd ), ::nMaxLen )
   ELSE
      ::Buffer := Left( Left( ::Buffer, ::Pos - 1 ) + cChar + SubStr( ::Buffer, ::Pos ), ::nMaxEdit )
   ENDIF

   ::Changed := .T.
   ::Right( .F. )
   IF ::lPassword
      ::nPasswordLen := Min( ::nPasswordLen + 1, ::nMaxLen )
   ENDIF
   ::BadDate := ::Type == "D" .AND. IsBadDate( ::Buffer, ::cPicFunc )
   ::Display()

   RETURN Self

METHOD GoRight( lDisplay ) CLASS Get

   LOCAL nPos

   IF ! ::HasFocus
      RETURN Self
   ENDIF
   IF lDisplay == NIL
      lDisplay := .T.
   ENDIF

   ::TypeOut := .F.
   ::Clear := .F.
   IF ::Pos == ::nMaxEdit
      ::TypeOut := .T.
      RETURN Self
   ENDIF

   nPos := ::Pos + 1
   DO WHILE ! ::IsEditable( nPos ) .AND. nPos <= ::nMaxEdit
      nPos++
   ENDDO
   IF nPos <= ::nMaxEdit
      ::Pos := nPos
   ELSE
      ::TypeOut := .T.
   ENDIF
   IF lDisplay
      ::Display( .F. )
   ENDIF
   IF ::DecPos != NIL .AND. ::Pos > ::DecPos
      ::lDecPos := .T.
   ENDIF

   RETURN Self

METHOD GoLeft( lDisplay ) CLASS Get

   LOCAL nPos

   IF ! ::HasFocus
      RETURN Self
   ENDIF
   IF lDisplay == NIL
      lDisplay := .T.
   ENDIF

   ::TypeOut := .F.
   ::Clear := .F.
   IF ::Pos == ::FirstEditable()
      ::TypeOut := .T.
      RETURN Self
   ENDIF

   nPos := ::Pos - 1
   DO WHILE ! ::IsEditable( nPos ) .AND. nPos > 0
      nPos--
   ENDDO
   IF nPos > 0
      ::Pos := nPos
   ELSE
      ::TypeOut := .T.
   ENDIF
   IF lDisplay
      ::Display( .F. )
   ENDIF

   RETURN Self

METHOD WordLeft() CLASS Get

   LOCAL nPos, nFirst

   IF ! ::HasFocus
      RETURN Self
   ENDIF

   ::TypeOut := .F.
   ::Clear := .F.
   nFirst := ::FirstEditable()
   IF ::Pos == nFirst
      ::TypeOut := .T.
      RETURN Self
   ENDIF

   nPos := ::Pos
   DO WHILE nPos > nFirst .AND. ( SubStr( ::Buffer, nPos - 1, 1 ) == " " .OR. ! ::IsEditable( nPos - 1 ) )
      nPos--
   ENDDO
   DO WHILE nPos > nFirst .AND. ! ( SubStr( ::Buffer, nPos - 1, 1 ) == " " .OR. ! ::IsEditable( nPos - 1 ) )
      nPos--
   ENDDO
   ::Pos := nPos
   ::Display( .F. )

   RETURN Self

METHOD WordRight() CLASS Get

   LOCAL nPos, nLast

   IF ! ::HasFocus
      RETURN Self
   ENDIF

   ::TypeOut := .F.
   ::Clear := .F.
   nLast := ::LastEditable()
   IF ::Pos == nLast
      ::TypeOut := .T.
      RETURN Self
   ENDIF

   nPos := ::Pos
   DO WHILE nPos < nLast .AND. ! ( SubStr( ::Buffer, nPos, 1 ) == " " .OR. ! ::IsEditable( nPos ) )
      nPos++
   ENDDO
   DO WHILE nPos < nLast .AND. ( SubStr( ::Buffer, nPos, 1 ) == " " .OR. ! ::IsEditable( nPos ) )
      nPos++
   ENDDO
   ::Pos := nPos
   ::Display( .F. )

   RETURN Self

/* Moves to the first decimal place, reformatting the integer part. */
METHOD ToDecPos() CLASS Get

   LOCAL xValue

   IF ! ::HasFocus .OR. ::DecPos == NIL
      RETURN Self
   ENDIF

   IF ::Pos == ::FirstEditable() .AND. ::Type == "N" .AND. ;
         ( LastKey() == Asc( "." ) .OR. LastKey() == Asc( "," ) )
      ::DeleteAll()
   ENDIF

   ::TypeOut := .F.
   ::Clear := .F.
   ::lEdit := .T.
   xValue := ::UnTransform()
   ::Buffer := ::PutMask( xValue, .F. )
   ::Pos := ::DecPos + 1
   ::lDecPos := .T.
   ::Display( .T. )
   ::VarPut( xValue, .T. )

   RETURN Self

METHOD IsEditable( nPos ) CLASS Get

   LOCAL c

   IF Empty( ::cPicMask )
      RETURN .T.
   ENDIF
   IF ::nMaxEdit == NIL .OR. nPos > ::nMaxEdit
      RETURN .F.
   ENDIF

   c := Upper( SubStr( ::cPicMask, nPos, 1 ) )
   DO CASE
   CASE ::Type == "C"
      RETURN c $ "!ANXLY9#"
   CASE ::Type == "N"
      RETURN c $ "9#$*"
   CASE ::Type == "D"
      RETURN c == "9"
   CASE ::Type == "L"
      RETURN c $ "LY"
   ENDCASE

   RETURN .F.

/* The character to put at Pos for a typed cChar, "" when not allowed. */
METHOD Input( cChar ) CLASS Get

   LOCAL cPic

   DO CASE
   CASE ::Type == "N"
      DO CASE
      CASE cChar == "-"
         IF ::DecPos > 0 .AND. ::Pos > ::DecPos
            ::ToDecPos()
            RETURN ""
         ENDIF
         ::Minus := .T.
      CASE cChar == "." .OR. cChar == ","
         ::ToDecPos()
         RETURN ""
      CASE ! cChar $ "0123456789" .OR. Len( cChar ) != 1
         RETURN ""
      ENDCASE

   CASE ::Type == "D"
      IF ! cChar $ "0123456789" .OR. Len( cChar ) != 1
         RETURN ""
      ENDIF

   CASE ::Type == "L"
      IF ! Upper( cChar ) $ "YNTF" .OR. Len( cChar ) != 1
         RETURN ""
      ENDIF
      IF Upper( cChar ) $ "YN"
         cChar := Upper( cChar )
      ENDIF
   ENDCASE

   IF ! Empty( ::cPicFunc )
      IF "R" $ ::cPicFunc .AND. "E" $ ::cPicFunc
         cChar := SubStr( Transform( cChar, ::cPicFunc ), 4, 1 )
      ELSE
         cChar := Left( Transform( cChar, ::cPicFunc ), 1 )
      ENDIF
   ENDIF

   IF ! Empty( ::cPicMask )
      cPic := SubStr( ::cPicMask, ::Pos, 1 )
      DO CASE
      CASE cPic == "A"
         IF ! IsAlpha( cChar )
            cChar := ""
         ENDIF
      CASE cPic == "N"
         IF ! IsAlpha( cChar ) .AND. ! IsDigit( cChar )
            cChar := ""
         ENDIF
      CASE cPic == "9"
         IF ! IsDigit( cChar ) .AND. ( cChar != "-" .OR. ::Type != "N" )
            cChar := ""
         ENDIF
      CASE cPic == "#"
         IF ! IsDigit( cChar ) .AND. ! cChar == " " .AND. ! cChar $ ".+-"
            cChar := ""
         ENDIF
      CASE cPic == "L"
         IF ! Upper( cChar ) $ "YNTF"
            cChar := ""
         ENDIF
      CASE cPic == "Y"
         IF ! Upper( cChar ) $ "YN"
            cChar := ""
         ENDIF
      CASE ( cPic == "$" .OR. cPic == "*" ) .AND. ::Type == "N"
         IF ! IsDigit( cChar ) .AND. cChar != "-"
            cChar := ""
         ENDIF
      OTHERWISE
         cChar := Transform( cChar, cPic )
      ENDCASE
   ENDIF

   RETURN cChar

/* The edit buffer of a value: Transform() with the picture, adjusted for
   editing (lEdit, default HasFocus). */
METHOD PutMask( xValue, lEdit ) CLASS Get

   LOCAL cBuffer, cFunc, cMask, n, c, nFirst, nLast, nWidth

   IF lEdit == NIL
      lEdit := ::HasFocus
   ENDIF
   IF xValue == NIL
      xValue := ::UnTransform()
   ENDIF
   IF xValue == NIL
      xValue := ::xVarGet
   ENDIF
   IF xValue == NIL
      xValue := ::VarGet()
   ENDIF

   IF ::Type == NIL
      ::Type := ValType( xValue )
      ::Picture := ::cOrigPicture
   ENDIF

   cFunc := ::cPicFunc
   cMask := ::cPicMask
   IF cMask == NIL
      cMask := ""
   ENDIF

   IF xValue == NIL .OR. ValType( xValue ) $ "AB"
      ::nMaxLen := 0
      RETURN NIL
   ENDIF

   IF ::HasFocus
      cFunc := StrTran( cFunc, "B", "" )
      IF cFunc == "@"
         cFunc := ""
      ENDIF
   ENDIF
   IF lEdit .AND. ::lEdit .AND. ( "*" $ cMask .OR. "$" $ cMask )
      cMask := StrTran( StrTran( cMask, "*", "9" ), "$", "9" )
   ENDIF

   IF ::Type == "D" .AND. ::lForceCentury != NIL
      __SetCentury( ::lForceCentury )
   ENDIF
   IF Empty( cFunc )
      cBuffer := Transform( xValue, iif( ::lCleanZero .AND. ! ::HasFocus, "@Z ", "" ) + cMask )
   ELSE
      cBuffer := Transform( xValue, cFunc + iif( ::lCleanZero .AND. ! ::HasFocus, "Z", "" ) + " " + cMask )
   ENDIF
   IF ::Type == "D" .AND. ::lForceCentury != NIL
      __SetCentury( ::lCentury )
   ENDIF

   IF ::Type == "N"
      ::lDispLenChanged := "DB" $ cBuffer .OR. "CR" $ cBuffer .OR. "(" $ cBuffer .OR. ")" $ cBuffer
      IF ::lDispLenChanged
         nWidth := iif( ::nMaxLen != NIL, ::nMaxLen, Len( cMask ) )
         IF "(" $ cFunc .OR. ")" $ cFunc
            ::nDispLenReduce := 1
            IF xValue >= 0
               cBuffer := PadR( cBuffer, nWidth )
            ENDIF
         ELSEIF "C" $ cFunc
            ::nDispLenReduce := 3
            IF xValue < 0
               cBuffer := PadR( cBuffer, nWidth )
            ENDIF
         ELSEIF "X" $ cFunc
            ::nDispLenReduce := 3
            IF xValue >= 0
               cBuffer := PadR( cBuffer, nWidth )
            ENDIF
         ENDIF
      ENDIF
      ::lMinusPrinted := xValue < 0
   ELSE
      ::lDispLenChanged := .F.
   ENDIF

   ::nMaxLen := Len( cBuffer )
   ::nMaxEdit := ::nMaxLen
   IF ::nDispLen == NIL .OR. ! ::lDispLen
      ::nDispLen := ::nMaxLen
   ENDIF

   IF lEdit .AND. ::Type == "N" .AND. ! Empty( cMask )
      nFirst := ::FirstEditable()
      nLast := ::LastEditable()
      IF "E" $ cFunc
         cMask := Left( cMask, nFirst - 1 ) + SwapPoint( SubStr( cMask, nFirst, nLast - nFirst + 1 ) ) + ;
            SubStr( cMask, nLast + 1 )
      ENDIF
      /* The separators of the template are kept in the buffer. */
      FOR n := 1 TO Len( cMask )
         c := SubStr( cMask, n, 1 )
         IF c $ ",." .AND. SubStr( cBuffer, n, 1 ) $ ",."
            cBuffer := Stuff( cBuffer, n, 1, c )
         ENDIF
      NEXT
      IF ::lEdit .AND. Empty( xValue )
         cBuffer := StrTran( cBuffer, "0", " " )
      ENDIF
      IF ::lDecRev
         cBuffer := Left( cBuffer, nFirst - 1 ) + SwapPoint( SubStr( cBuffer, nFirst, nLast - nFirst + 1 ) ) + ;
            SubStr( cBuffer, nLast + 1 )
      ENDIF
   ENDIF

   IF ::Type == "N"
      IF ::lDispLenChanged .AND. ( "(" $ ::cPicFunc .OR. ")" $ ::cPicFunc .OR. ;
            "C" $ ::cPicFunc .OR. "X" $ ::cPicFunc )
         ::nMaxEdit := ::nMaxLen - ::nDispLenReduce
      ENDIF
   ELSEIF ::Type == "D"
      IF ::BadDate .AND. ::Buffer != NIL
         cBuffer := ::Buffer
      ELSEIF ::Buffer == NIL .AND. "E" $ ::cPicFunc
         cBuffer := ::DateBuffer( xValue )
      ENDIF
   ENDIF

   RETURN cBuffer

/* DToC() of a date with the @E order of day and month. */
METHOD DateBuffer( dValue ) CLASS Get

   LOCAL cText

   IF ::lForceCentury != NIL
      __SetCentury( ::lForceCentury )
   ENDIF
   cText := SwapDayMonth( DToC( dValue ) )
   IF ::lForceCentury != NIL
      __SetCentury( ::lCentury )
   ENDIF

   RETURN cText

METHOD BackSpace( lDisplay ) CLASS Get

   LOCAL nPos := ::Pos, nAt

   IF lDisplay == NIL
      lDisplay := .T.
   ENDIF

   /* A parenthesis left of the first editable position: the sign. */
   IF nPos > 1 .AND. nPos == ::FirstEditable() .AND. ::Minus
      nAt := At( "(", Left( ::Buffer, nPos - 1 ) )
      IF nAt > 0 .AND. SubStr( ::cPicMask, nAt, 1 ) != "("
         ::lEdit := .T.
         ::Buffer := Stuff( ::Buffer, nAt, 1, " " )
         ::Changed := .T.
         IF lDisplay
            ::Display()
         ENDIF
         RETURN Self
      ENDIF
   ENDIF

   ::Left()
   IF ::Pos < nPos
      ::Delete( lDisplay )
   ENDIF

   RETURN Self

METHOD DelChar( lDisplay ) CLASS Get

   LOCAL nEnd := ::nMaxLen, n, cOld

   IF lDisplay == NIL
      lDisplay := .T.
   ENDIF

   ::Clear := .F.
   ::lEdit := .T.

   IF ::lPicComplex
      FOR n := ::Pos TO nEnd
         IF ! ::IsEditable( n )
            EXIT
         ENDIF
      NEXT
      nEnd := n - 1
   ENDIF

   IF ::Type == "N" .AND. SubStr( ::Buffer, ::Pos, 1 ) $ "(-"
      ::Minus := .F.
   ENDIF

   IF "K+" $ ::cPicFunc .AND. ::Pos == ::FirstEditable()
      ::DeleteAll()
   ELSE
      cOld := ::Buffer
      ::Buffer := PadR( Left( ::Buffer, ::Pos - 1 ) + SubStr( ::Buffer, ::Pos + 1, nEnd - ::Pos ) + " " + ;
         SubStr( ::Buffer, nEnd + 1 ), ::nMaxLen )
      IF ::lPassword .AND. ( ! cOld == ::Buffer .OR. ::nPasswordLen >= ::Pos )
         ::nPasswordLen := Max( 0, ::nPasswordLen - 1 )
      ENDIF
   ENDIF

   ::BadDate := ::Type == "D" .AND. IsBadDate( ::Buffer, ::cPicFunc )
   ::Changed := .T.
   IF lDisplay
      ::Display()
   ENDIF

   RETURN Self

/* Empties the buffer: the empty value of the type, formatted. */
METHOD DeleteAll() CLASS Get

   LOCAL xValue

   ::lEdit := .T.
   ::lUndo := .F.

   DO CASE
   CASE ::Type == "C"
      xValue := Space( ::nMaxLen )
   CASE ::Type == "N"
      xValue := 0
      ::Minus := .F.
   CASE ::Type == "D"
      xValue := SToD( "" )
      ::BadDate := .F.
   CASE ::Type == "L"
      xValue := .F.
   ENDCASE

   ::Buffer := ::PutMask( xValue, .T. )
   ::Pos := ::FirstEditable()
   IF ::lPassword
      ::nPasswordLen := 0
   ENDIF

   /* Separators of a numeric picture stay visible while typing. */
   IF ::Type == "N" .AND. ::Buffer != NIL .AND. ! Empty( ::cPicture ) .AND. ;
         "," $ ::cPicture .AND. "." $ ::cPicture
      IF ( "R" $ ::cPicFunc .AND. ! "E" $ ::cPicFunc ) .OR. Empty( ::cPicFunc )
         ::Buffer := Transform( StrTran( StrTran( ::Buffer, ".", "" ), ",", "" ), ::cPicture )
      ELSEIF "E" $ ::cPicFunc
         ::Buffer := SwapPoint( Transform( ::Buffer, iif( "R" $ ::cPicFunc, ::cPicMask, ::cPicture ) ) )
      ENDIF
   ENDIF

   RETURN Self

METHOD DelEnd() CLASS Get

   LOCAL nPos := ::Pos

   IF ! ::HasFocus
      RETURN Self
   ENDIF

   ::Pos := ::nMaxEdit
   ::Delete( .F. )
   DO WHILE ::Pos > nPos
      ::BackSpace( .F. )
   ENDDO
   ::Display()

   RETURN Self

METHOD DelLeft() CLASS Get

   ::Left( .F. )
   ::Delete( .F. )
   ::Right()

   RETURN Self

METHOD DelRight() CLASS Get

   ::Right( .F. )
   ::Delete( .F. )
   ::Left()

   RETURN Self

METHOD DelWordLeft() CLASS Get

   IF ::HasFocus
      ::WordLeft()
      ::DelWordRight()
   ENDIF

   RETURN Self

METHOD DelWordRight() CLASS Get

   LOCAL nPos, nCount := 0

   IF ! ::HasFocus
      RETURN Self
   ENDIF

   ::TypeOut := .F.
   ::Clear := .F.
   IF ::Pos == ::nMaxEdit
      ::TypeOut := .T.
      RETURN Self
   ENDIF

   nPos := ::Pos
   DO WHILE nPos <= ::nMaxEdit .AND. ! SubStr( ::Buffer, nPos, 1 ) == " " .AND. ::IsEditable( nPos )
      nPos++
      nCount++
   ENDDO
   DO WHILE nPos <= ::nMaxEdit .AND. SubStr( ::Buffer, nPos, 1 ) == " " .AND. ::IsEditable( nPos )
      nPos++
      nCount++
   ENDDO
   DO WHILE nCount > 0
      ::Delete( .F. )
      nCount--
   ENDDO
   ::Display()

   RETURN Self

METHOD SetColorSpec( cColorSpec ) CLASS Get

   ::cColorSpec := GetColors( cColorSpec )

   RETURN ::cColorSpec

METHOD SetPicture( cPicture ) CLASS Get

   IF cPicture != NIL
      ::nDispLen := NIL
      ::cPicture := cPicture
      ::ParsePict( cPicture )
      IF ::nDispLen == NIL .OR. ! ::lDispLen
         ::nDispLen := ::nMaxLen
      ENDIF
      ::cOrigPicture := cPicture
   ENDIF

   RETURN ::cPicture

METHOD HitTest( nRow, nCol ) CLASS Get

   IF ValType( ::Control ) == "O"
      RETURN ::Control:HitTest( nRow, nCol )
   ENDIF
   IF ::Row != nRow
      RETURN HIT_NOWHERE
   ENDIF
   IF ::nDispLen == NIL
      ::nDispLen := 1
   ENDIF
   IF nCol >= ::Col .AND. nCol <= ::Col + ::nDispLen + iif( ::cDelimit == NIL, 0, 2 )
      RETURN HIT_CLIENT
   ENDIF

   RETURN HIT_NOWHERE

METHOD FirstEditable() CLASS Get

   LOCAL n

   IF ::nMaxLen != NIL
      FOR n := 1 TO ::nMaxLen
         IF ::IsEditable( n )
            RETURN n
         ENDIF
      NEXT
   ENDIF
   ::TypeOut := .T.

   RETURN 0

METHOD LastEditable() CLASS Get

   LOCAL n

   IF ::nMaxLen != NIL
      FOR n := ::nMaxLen TO 1 STEP -1
         IF ::IsEditable( n )
            RETURN n
         ENDIF
      NEXT
   ENDIF
   ::TypeOut := .T.

   RETURN 0

FUNCTION GetNew( nRow, nCol, bVarBlock, cVarName, cPicture, cColor )

   RETURN Get():New( nRow, nCol, bVarBlock, cVarName, cPicture, cColor )

/* The colors of a GET: unselected, enhanced, caption, accelerator; from
   SetColor() when cColorSpec is not a string. */
STATIC FUNCTION GetColors( cColorSpec )

   LOCAL cCur := SetColor(), nUns, nOther, aOut, n

   IF ValType( cColorSpec ) != "C"
      IF Set( _SET_INTENSITY )
         cColorSpec := hb_ColorIndex( cCur, CLR_UNSELECTED ) + "," + ;
            hb_ColorIndex( cCur, CLR_ENHANCED ) + "," + ;
            hb_ColorIndex( cCur, CLR_STANDARD ) + "," + ;
            hb_ColorIndex( cCur, CLR_BACKGROUND )
      ELSE
         cColorSpec := hb_ColorIndex( cCur, CLR_STANDARD )
      ENDIF
   ENDIF

   nUns := Max( hb_ColorToN( hb_ColorIndex( cColorSpec, CLR_GET_UNSELECTED ) ), 0 )
   aOut := { hb_NToColor( nUns ) }
   FOR n := CLR_GET_ENHANCED TO CLR_GET_ACCEL
      nOther := hb_ColorToN( hb_ColorIndex( cColorSpec, n ) )
      AAdd( aOut, hb_NToColor( iif( nOther != -1, nOther, nUns ) ) )
   NEXT

   RETURN aOut[ 1 ] + "," + aOut[ 2 ] + "," + aOut[ 3 ] + "," + aOut[ 4 ]

FUNCTION __GUIColor( cPair, nPos )

   RETURN hb_ColorIndex( cPair, nPos - 1 )

FUNCTION IsDefColor()

   RETURN Upper( SetColor() ) == "W/N,N/W,N/N,N/N,N/W"

FUNCTION MemVarBlock( cName )

   IF ValType( cName ) == "C" .AND. __mvScope( cName ) > 0
      RETURN {| x | iif( x == NIL, __mvGet( cName ), __mvPut( cName, x ) ) }
   ENDIF

   RETURN NIL

FUNCTION FieldBlock( cName )

   IF ValType( cName ) == "C"
      RETURN {| x | iif( x == NIL, FieldGet( FieldPos( cName ) ), FieldPut( FieldPos( cName ), x ) ) }
   ENDIF

   RETURN NIL

FUNCTION FieldWBlock( cName, nArea )

   IF ValType( cName ) == "C" .AND. ValType( nArea ) == "N"
      RETURN {| x | iif( x == NIL, ( nArea )->( FieldGet( FieldPos( cName ) ) ), ;
         ( nArea )->( FieldPut( FieldPos( cName ), x ) ) ) }
   ENDIF

   RETURN NIL

/* The SET DATE format as a template of 9s. */
STATIC FUNCTION DateMask()

   LOCAL cMask := Upper( Set( _SET_DATEFORMAT ) )

   RETURN StrTran( StrTran( StrTran( cMask, "Y", "9" ), "M", "9" ), "D", "9" )

/* Number of digit places of a numeric template. */
STATIC FUNCTION NumericPlaces( cMask )

   LOCAL n, nCount := 0

   FOR n := 1 TO Len( cMask )
      IF SubStr( cMask, n, 1 ) $ "9#*$ %"
         nCount++
      ENDIF
   NEXT

   RETURN nCount

/* cText without the characters marked by a non-blank in cMarks. */
STATIC FUNCTION DropMarked( cText, cMarks )

   LOCAL cOut := "", n

   FOR n := 1 TO Len( cText )
      IF Empty( SubStr( cMarks, n, 1 ) )
         cOut += SubStr( cText, n, 1 )
      ENDIF
   NEXT

   RETURN cOut

/* Exchanges "." and ",". */
STATIC FUNCTION SwapPoint( cText )

   RETURN StrTran( StrTran( StrTran( cText, ".", Chr( 1 ) ), ",", "." ), Chr( 1 ), "," )

/* Exchanges day and month of a date text (the @E function). */
STATIC FUNCTION SwapDayMonth( cDate )

   IF Left( Set( _SET_DATEFORMAT ), 2 ) == "yy"
      IF __SetCentury()
         RETURN Left( cDate, 5 ) + SubStr( cDate, 9, 2 ) + SubStr( cDate, 8, 1 ) + SubStr( cDate, 6, 2 )
      ENDIF
      RETURN Left( cDate, 3 ) + SubStr( cDate, 7, 2 ) + SubStr( cDate, 6, 1 ) + SubStr( cDate, 4, 2 )
   ENDIF

   RETURN SubStr( cDate, 4, 3 ) + Left( cDate, 3 ) + SubStr( cDate, 7 )

/* A date buffer that is not empty and not a valid date. */
STATIC FUNCTION IsBadDate( cBuffer, cPicFunc )

   IF Empty( cBuffer )
      RETURN .F.
   ENDIF
   IF "E" $ cPicFunc
      cBuffer := SwapDayMonth( cBuffer )
   ENDIF
   IF Empty( StrTran( StrTran( StrTran( cBuffer, "/", "" ), "-", "" ), ".", "" ) )
      RETURN .F.
   ENDIF

   RETURN Empty( CToD( cBuffer ) )

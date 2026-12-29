/*
 * cttools.prg – functions of CT that work with other functions of the
 * runtime: drives and file names, GET lists, keys pressed later, the
 * clock on the screen, traps of the input.
 * After the behaviour of xHarbour (`source/ct/*.prg`) and of Harbour
 * (`contrib/hbct`).
 */
/*
 * SPDX-License-Identifier: GPL-2.0-or-later
 *
 * Parts of this file come from Harbour (contrib/hbct/getinfo.prg,
 * getsecrt.prg) and were changed for rHarbour in 2026:
 *
 * Copyright 1999-2001 Viktor Szakats (vszakats.net/harbour)
 * Copyright 2004 Philip Chee <philip@aleytys.pc.my>
 * Copyright 2007 Przemyslaw Czerpak <druzus / at / priv.onet.pl>
 *
 * They keep the license of Harbour: the GNU GPL version 2 or any later
 * version, with the special exception of the Harbour Project. See the
 * files LICENSE, LICENSE-EXCEPTION and NOTICE.md.
 */

#include "color.ch"
#include "fileio.ch"
#include "getexit.ch"
#include "inkey.ch"
#include "setcurs.ch"

MEMVAR GetList

/* Background tasks of KeySec(), KeyTime() and ShowTime(). */
STATIC s_hKeySec, s_hKeyTime, s_hShowTime

/* Functions of TrapInput() and TrapShift(). */
STATIC s_cInput, s_lInputParam, s_cShift, s_nShiftKeys

/* ----- small helpers ------------------------------------------------ */

/* Default( @xVar, xValue ): the value for a variable that is NIL. */
FUNCTION Default( xVar, xValue )

   IF xVar == NIL
      xVar := xValue
   ENDIF

   RETURN NIL

FUNCTION SetRC( nRow, nCol )

   SetPos( nRow, nCol )

   RETURN ""

/* CSetCurs( [lOn] ): switches the cursor, returns whether it was on. */
FUNCTION CSetCurs( lOn )

   LOCAL nOld

   IF HB_ISLOGICAL( lOn )
      nOld := SetCursor( iif( lOn, SC_NORMAL, SC_NONE ) )
   ELSE
      nOld := SetCursor()
   ENDIF

   RETURN nOld != SC_NONE

FUNCTION CSetKey( nKey )
   RETURN SetKey( nKey )

/* CSetCent( [lOn] ): SET CENTURY, returns the old setting. */
FUNCTION CSetCent( lOn )

   IF lOn == NIL
      RETURN __SetCentury()
   ENDIF

   RETURN __SetCentury( lOn )

FUNCTION SaveSetKey()
   RETURN hb_SetKeySave()

/* RestSetKey( aKeys ): puts back the keys of SaveSetKey(). */
FUNCTION RestSetKey( aKeys )

   hb_SetKeySave( iif( aKeys == NIL, {}, aKeys ) )

   RETURN .T.

/* Occurs( cSearch, cString ): how many times a string is in another one,
   overlapping ones too. */
FUNCTION Occurs( cSearch, cString )

   LOCAL nCount := 0, nPos := 0

   IF HB_ISSTRING( cSearch ) .AND. HB_ISSTRING( cString )
      DO WHILE ( nPos := hb_At( cSearch, cString, nPos + 1 ) ) > 0
         nCount++
      ENDDO
   ENDIF

   RETURN nCount

FUNCTION AlloFree()
   RETURN Memory( 0 )

/* The parts of SetColor() that `?`, GET and the others use. */
FUNCTION Standard()

   ColorSelect( CLR_STANDARD )

   RETURN ""

FUNCTION Enhanced()

   ColorSelect( CLR_ENHANCED )

   RETURN ""

FUNCTION Unselected()

   ColorSelect( CLR_UNSELECTED )

   RETURN ""

/* ----- tables ------------------------------------------------------- */

FUNCTION FieldNum( cField )
   RETURN FieldPos( cField )

FUNCTION FieldSize( nField )
   RETURN FieldLen( nField )

FUNCTION FieldDeci( nField )
   RETURN FieldDec( nField )

/* DbfSize(): the size of the current table in bytes; 0 without one. */
FUNCTION DbfSize()

   IF ! Used()
      RETURN 0
   ENDIF

   RETURN Header() + LastRec() * RecSize() + 1

/* ----- drives and files --------------------------------------------- */

/* The drive of an argument as "C:", the current one by default. */
STATIC FUNCTION DriveOf( cDrive )

   IF ! HB_ISSTRING( cDrive ) .OR. ! IsAlpha( cDrive )
      cDrive := DiskName()
   ENDIF

   RETURN Left( cDrive, 1 ) + ":"

/* DiskReady( [cDrive], [lDialog] ): whether the drive can be read. */
FUNCTION DiskReady( cDrive, lDialog )

   LOCAL cCurrent, lReady

   cDrive := DriveOf( cDrive )
   IF ! HB_ISLOGICAL( lDialog ) .OR. ! lDialog
      RETURN IsDisk( cDrive )
   ENDIF
   cCurrent := DiskName()
   IF ( lReady := DiskChange( cDrive ) )
      DiskChange( cCurrent )
   ENDIF

   RETURN lReady

/* DiskReadyW( [cDrive], [lTest] ): whether the drive can be written;
   tries it in the current directory of the drive. */
FUNCTION DiskReadyW( cDrive, lTest )

   LOCAL cCurrent := DiskName(), hFile, cName, lReady := .F.

   IF HB_ISLOGICAL( lTest ) .AND. ! lTest
      RETURN .F.
   ENDIF
   IF DiskChange( DriveOf( cDrive ) )
      hFile := hb_FTempCreateEx( @cName, "." )
      IF hFile != F_ERROR
         FClose( hFile )
         FErase( cName )
         lReady := .T.
      ENDIF
      DiskChange( cCurrent )
   ENDIF

   RETURN lReady

/* DiskFree(), DiskTotal() and DiskUsed( [cDrive] ): bytes, 0 for a drive
   that is not ready. */
FUNCTION DiskFree( cDrive )
   RETURN SpaceOf( cDrive, HB_DISK_FREE )

FUNCTION DiskTotal( cDrive )
   RETURN SpaceOf( cDrive, HB_DISK_TOTAL )

FUNCTION DiskUsed( cDrive )
   RETURN SpaceOf( cDrive, HB_DISK_USED )

STATIC FUNCTION SpaceOf( cDrive, nType )

   cDrive := DriveOf( cDrive )

   RETURN iif( DiskReady( cDrive ), hb_DiskSpace( cDrive, nType ), 0 )

/* FloppyType( [cDrive] ): 1 to 4 for 360 KB, 1.2 MB, 720 KB and 1.44 MB,
   0 for any other disk. */
FUNCTION FloppyType( cDrive )

   LOCAL nType

   cDrive := DriveOf( cDrive )
   nType := DriveType( cDrive )
   IF nType != 1 .AND. nType != 2
      RETURN 0
   ENDIF

   RETURN AScan( { 368640, 1228800, 737280, 1457664 }, DiskTotal( cDrive ) )

FUNCTION IsDir( cDir )
   RETURN IsDirectory( cDir )

/*
 * FileValid( cFile, [nName], [nExt], [lWithoutExt], [lSpaces] ) -> lValid
 * Whether a name without a path is a file name of nName (8) characters
 * and an extension of nExt (3).
 */
FUNCTION FileValid( cFile, nName, nExt, lWithoutExt, lSpaces )

   LOCAL nPoint, cName, cExt

   IF ! HB_ISSTRING( cFile ) .OR. Empty( cFile )
      RETURN .F.
   ENDIF
   hb_default( @nName, 8 )
   hb_default( @nExt, 3 )
   hb_default( @lWithoutExt, .T. )
   hb_default( @lSpaces, .F. )
   IF nExt <= 0
      nExt := 0
      lWithoutExt := .T.
   ENDIF

   cFile := RTrim( cFile )
   nPoint := At( ".", cFile )
   cName := iif( nPoint == 0, cFile, Left( cFile, nPoint - 1 ) )
   cExt := iif( nPoint == 0, "", SubStr( cFile, nPoint + 1 ) )

   IF nPoint > 0 .AND. nExt == 0
      RETURN .F.
   ENDIF
   IF Empty( cName ) .OR. Len( cName ) > nName .OR. Len( cExt ) > nExt
      RETURN .F.
   ENDIF
   IF Empty( cExt ) .AND. ! lWithoutExt
      RETURN .F.
   ENDIF

   RETURN NameChars( cName, lSpaces ) .AND. NameChars( cExt, lSpaces )

/* Characters that names of DOS cannot have. */
STATIC FUNCTION NameChars( cName, lSpaces )

   LOCAL i, cChar

   FOR i := 1 TO Len( cName )
      cChar := SubStr( cName, i, 1 )
      IF cChar == " "
         IF ! lSpaces
            RETURN .F.
         ENDIF
      ELSEIF Asc( cChar ) < 32 .OR. Asc( cChar ) == 127 .OR. cChar $ '"*+,./:;<=>?[\]|'
         RETURN .F.
      ENDIF
   NEXT

   RETURN .T.

/*
 * TempFile( [cDir], [cExt], [nAttribute] ) -> cName
 * Makes an empty file with a new name and returns the name without the
 * directory, "" when it cannot.
 */
FUNCTION TempFile( cDir, cExt, nAttr )

   LOCAL hFile, cName, nPos

   IF ! HB_ISSTRING( cDir ) .OR. Empty( cDir )
      cDir := "."
   ENDIF
   IF HB_ISSTRING( cExt ) .AND. ! Empty( cExt )
      cExt := iif( Left( cExt, 1 ) == ".", "", "." ) + cExt
   ELSE
      cExt := ""
   ENDIF
   IF ! HB_ISNUMERIC( nAttr )
      nAttr := SetFCreate()
   ENDIF
   hFile := hb_FTempCreateEx( @cName, cDir, , cExt, nAttr )
   IF hFile == F_ERROR
      RETURN ""
   ENDIF
   FClose( hFile )
   nPos := Max( RAt( "/", cName ), RAt( "\", cName ) )

   RETURN SubStr( cName, nPos + 1 )

/* ----- GET lists ---------------------------------------------------- */

/* SaveGets(): takes the GETs of the variable GetList away. */
FUNCTION SaveGets()

   LOCAL aGets := GetList

   GetList := {}

   RETURN aGets

FUNCTION RestGets( aGets )

   GetList := aGets

   RETURN .T.

FUNCTION CountGets()
   RETURN Len( GetList )

/* CurrentGet(): the number of the active GET, 0 for none. */
FUNCTION CurrentGet()

   LOCAL oActive := GetActive()

   RETURN AScan( GetList, {| oGet | oGet == oActive } )

/* GetFldRow(), GetFldCol(), GetFldVar( [nGet] ): the row, the column and
   the name of the variable of a GET, the active one by default; -1 for
   none. */
FUNCTION GetFldRow( nGet )

   LOCAL oGet := GetNumber( nGet )

   RETURN iif( oGet == NIL, -1, oGet:Row )

FUNCTION GetFldCol( nGet )

   LOCAL oGet := GetNumber( nGet )

   RETURN iif( oGet == NIL, -1, oGet:Col )

FUNCTION GetFldVar( nGet )

   LOCAL oGet := GetNumber( nGet )

   RETURN iif( oGet == NIL, -1, oGet:Name )

STATIC FUNCTION GetNumber( nGet )

   IF ! HB_ISNUMERIC( nGet )
      nGet := CurrentGet()
   ENDIF

   RETURN iif( nGet >= 1 .AND. nGet <= Len( GetList ), GetList[ nGet ], NIL )

/*
 * GetInput( xValue, [nRow], [nCol], [lSay], [xPrompt] ) -> xValue
 * One GET with an own READ; with lSay the value stays on the screen in
 * the color of SAY.
 */
FUNCTION GetInput( xValue, nRow, nCol, lSay, xPrompt )

   LOCAL GetList := {}

   IF HB_ISNUMERIC( nRow )
      SetPos( nRow, iif( HB_ISNUMERIC( nCol ), nCol, Col() ) )
   ENDIF
   IF xPrompt != NIL
      DispOut( xPrompt )
      SetPos( Row(), Col() + 1 )
   ENDIF
   nRow := Row()
   nCol := Col()
   @ nRow, nCol GET xValue
   READ
   IF HB_ISLOGICAL( lSay ) .AND. lSay
      SetPos( nRow, nCol )
      DispOut( xValue )
   ENDIF

   RETURN xValue

/*
 * GetPassword( oGet, [nLen] ): a reader of a GET that shows an asterisk
 * for each character and stores the text itself.
 */
PROCEDURE GetPassword( oGet, nLen )

   LOCAL cText := "", nKey

   IF ! GetPreValidate( oGet )
      RETURN
   ENDIF
   IF ! HB_ISNUMERIC( nLen )
      nLen := Len( oGet:VarGet() )
   ENDIF
   oGet:SetFocus()
   DO WHILE oGet:exitState == GE_NOEXIT
      IF oGet:typeOut
         oGet:exitState := GE_ENTER
      ENDIF
      DO WHILE oGet:exitState == GE_NOEXIT
         SetCursor( SC_NORMAL )
         nKey := Inkey( 0 )
         SetCursor( SC_NONE )
         DO CASE
         CASE nKey >= 32 .AND. nKey <= 255
            IF Len( cText ) < nLen
               cText += Chr( nKey )
               GetApplyKey( oGet, Asc( "*" ) )
            ENDIF
         CASE nKey == K_BS
            cText := Left( cText, Len( cText ) - 1 )
            GetApplyKey( oGet, nKey )
         CASE nKey == K_ESC
            oGet:Undo()
            oGet:exitState := GE_ESCAPE
         CASE nKey == K_ENTER
            GetApplyKey( oGet, nKey )
         ENDCASE
      ENDDO
      IF ! GetPostValidate( oGet )
         oGet:exitState := GE_NOEXIT
      ENDIF
   ENDDO
   oGet:KillFocus()
   IF oGet:exitState != GE_ESCAPE
      oGet:VarPut( PadR( cText, nLen ) )
   ENDIF

   RETURN

/* ----- the screen --------------------------------------------------- */

/*
 * ScreenMark( cSearch, cnColor, [lCase], [lAll], [cBefore], [cAfter] )
 * Finds a text on the screen and changes its color, with lAll every one.
 * cBefore and cAfter are characters that may be next to it. Without
 * lCase == .F. the case of letters counts.
 */
FUNCTION ScreenMark( cSearch, xColor, lCase, lAll, cBefore, cAfter )

   LOCAL nWidth := MaxCol() + 1
   LOCAL cScreen := ScreenText( 0, 0, MaxRow(), MaxCol() )
   LOCAL nLen := Len( cSearch ), nPos := 0, nFirst, nLast, lFound := .F.

   IF HB_ISLOGICAL( lCase ) .AND. ! lCase
      cSearch := Upper( cSearch )
      cScreen := Upper( cScreen )
   ENDIF
   hb_default( @lAll, .F. )

   DO WHILE nLen > 0 .AND. ( nPos := hb_At( cSearch, cScreen, nPos + 1 ) ) > 0
      IF Neighbour( cScreen, nPos - 1, cBefore ) .AND. ;
         Neighbour( cScreen, nPos + nLen, cAfter )
         lFound := .T.
         /* A text over the end of a row goes on in the next one. */
         nFirst := nPos - 1
         DO WHILE nFirst < nPos + nLen - 1
            nLast := Min( nPos + nLen - 2, Int( nFirst / nWidth ) * nWidth + nWidth - 1 )
            ColorWin( Int( nFirst / nWidth ), nFirst % nWidth, ;
                      Int( nFirst / nWidth ), nLast % nWidth, xColor )
            nFirst := nLast + 1
         ENDDO
         IF ! lAll
            EXIT
         ENDIF
      ENDIF
   ENDDO

   RETURN lFound

STATIC FUNCTION Neighbour( cScreen, nPos, cAllowed )

   IF ! HB_ISSTRING( cAllowed ) .OR. cAllowed == ""
      RETURN .T.
   ENDIF

   RETURN nPos < 1 .OR. nPos > Len( cScreen ) .OR. SubStr( cScreen, nPos, 1 ) $ cAllowed

/*
 * ShowTime( [nRow], [nCol], [lNoSeconds], [cnColor], [l12], [lAmPm] )
 * Shows the time while the program waits for a key; without a row stops
 * it.
 */
FUNCTION ShowTime( nRow, nCol, lNoSeconds, xColor, l12, lAmPm )

   IF s_hShowTime != NIL
      hb_idleDel( s_hShowTime )
      s_hShowTime := NIL
   ENDIF
   IF HB_ISNUMERIC( nRow ) .AND. nRow >= 0 .AND. nRow <= hbct_MaxRow( .T. )
      s_hShowTime := hb_idleAdd( {|| __hbct_DspTime( nRow, nCol, lNoSeconds, xColor, l12, lAmPm ) } )
   ENDIF

   RETURN ""

/* ----- keys pressed later ------------------------------------------- */

/*
 * KeySec( [nKey], [nTime], [nCount], [lRestart] ) -> lActive
 * Presses a key after nTime seconds (negative: ticks of 1/18.2 s) of
 * waiting, nCount times (1, -1 for ever). With lRestart a key of the user
 * starts the time again. Without nKey ends it.
 */
FUNCTION KeySec( nKey, nTime, nCount, lRestart )

   LOCAL nStart := hb_MilliSeconds()

   IF s_hKeySec != NIL
      hb_idleDel( s_hKeySec )
      s_hKeySec := NIL
   ENDIF
   IF ! HB_ISNUMERIC( nKey )
      RETURN .F.
   ENDIF
   hb_default( @nTime, 0 )
   hb_default( @nCount, 1 )
   hb_default( @lRestart, .F. )
   nTime := iif( nTime < 0, -nTime / 18.2, nTime ) * 1000
   s_hKeySec := hb_idleAdd( {|| nStart := SecondsPassed( nKey, nTime, @nCount, lRestart, nStart ) } )

   RETURN .T.

/* The task of KeySec(); returns when the time started. */
STATIC FUNCTION SecondsPassed( nKey, nTime, nCount, lRestart, nStart )

   LOCAL nNow := hb_MilliSeconds()

   IF lRestart .AND. NextKey() != 0
      RETURN nNow
   ENDIF
   IF nCount == 0 .OR. nNow - nStart < nTime
      RETURN nStart
   ENDIF
   hb_keyPut( nKey )
   IF nCount > 0 .AND. --nCount == 0
      hb_idleDel( s_hKeySec )
      s_hKeySec := NIL
   ENDIF

   RETURN nNow

/*
 * KeyTime( [nKey], [cTime] ) -> lActive
 * Presses a key at a time "HH:MM:SS"; 99 as hours, minutes or seconds
 * presses it every hour of the day, minute of the hour or second of the
 * minute. Without nKey ends it.
 */
FUNCTION KeyTime( nKey, cTime )

   LOCAL nLast := -1

   IF s_hKeyTime != NIL
      hb_idleDel( s_hKeyTime )
      s_hKeyTime := NIL
   ENDIF
   IF ! HB_ISNUMERIC( nKey ) .OR. ! HB_ISSTRING( cTime )
      RETURN .F.
   ENDIF
   s_hKeyTime := hb_idleAdd( {|| nLast := TimeReached( nKey, cTime, nLast ) } )

   RETURN .T.

/* The task of KeyTime(); returns the last hour, minute or second in which
   it pressed the key. */
STATIC FUNCTION TimeReached( nKey, cTime, nLast )

   LOCAL cNow := Time(), nPos, nNow := -1, lEnd := .F.

   DO CASE
   CASE Val( Left( cTime, 2 ) ) == 99
      nPos := 1
   CASE Val( SubStr( cTime, 4, 2 ) ) == 99
      nPos := 4
   CASE Val( SubStr( cTime, 7, 2 ) ) == 99
      nPos := 7
   OTHERWISE
      nPos := 0
   ENDCASE

   IF nPos == 0
      lEnd := cNow > cTime
   ELSEIF Left( cNow, nPos - 1 ) == Left( cTime, nPos - 1 )
      nNow := Val( SubStr( cNow, nPos, 2 ) )
      lEnd := nNow == iif( nPos == 1, 23, 59 )
   ENDIF

   IF nNow > nLast .OR. ( nPos == 0 .AND. lEnd )
      hb_keyPut( nKey )
      nLast := nNow
   ELSE
      lEnd := .F.
   ENDIF
   IF lEnd
      hb_idleDel( s_hKeyTime )
      s_hKeyTime := NIL
   ENDIF

   RETURN nLast

/* ----- traps -------------------------------------------------------- */

/*
 * TrapInput( [cFunction], [lParam] ): a function that runs after each
 * key that a wait for a key reads; with lParam it gets the name and the
 * line of the waiting function. A number that it returns replaces the
 * key.
 */
FUNCTION TrapInput( cFunction, lParam )

   s_cInput := cFunction
   s_lInputParam := HB_ISLOGICAL( lParam ) .AND. lParam
   SetTrap()

   RETURN s_cInput

/*
 * TrapShift( [cFunction], [nKeys] ): a function that runs after a key
 * pressed together with Shift (1 or 2), Ctrl (4) or Alt (8).
 */
FUNCTION TrapShift( cFunction, nKeys )

   s_cShift := cFunction
   s_nShiftKeys := iif( HB_ISNUMERIC( nKeys ), nKeys, 0 )
   SetTrap()

   RETURN s_cShift

STATIC PROCEDURE SetTrap()

   SetInkeyAfterBlock( iif( Empty( s_cInput ) .AND. Empty( s_cShift ), NIL, {| nKey | Trap( nKey ) } ) )

   RETURN

STATIC FUNCTION Trap( nKey )

   LOCAL nState, xKey

   IF ! Empty( s_cInput )
      IF s_lInputParam
         xKey := &( s_cInput )( ProcName( 2 ), ProcLine( 2 ), "" )
      ELSE
         xKey := &( s_cInput )()
      ENDIF
      IF HB_ISNUMERIC( xKey )
         nKey := xKey
      ENDIF
   ENDIF
   IF ! Empty( s_cShift )
      nState := KbdStat()
      IF ( hb_bitAnd( nState, 3 ) != 0 .AND. hb_bitAnd( s_nShiftKeys, 3 ) != 0 ) .OR. ;
         hb_bitAnd( nState, s_nShiftKeys, 12 ) != 0
         &( s_cShift )()
      ENDIF
   ENDIF

   RETURN nKey

/* InkeyTrap( [nDelay] ): Inkey() that runs the block of SET KEY; waits
   for a key by default. */
FUNCTION InkeyTrap( nDelay )

   LOCAL nKey := Inkey( iif( HB_ISNUMERIC( nDelay ), nDelay, 0 ) )
   LOCAL bKey := SetKey( nKey )

   IF nKey != 0 .AND. bKey != NIL
      Eval( bKey, ProcName( 1 ), ProcLine( 1 ), "" )
   ENDIF

   RETURN nKey

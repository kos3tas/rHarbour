/*
 * The console part of the default error handler: the alert box and the
 * error log (behaviour of source/rtl/errorsys.prg of xHarbour). The VM
 * calls them from its DefError(); a program with its own ErrorSys() does
 * not use them.
 */
/*
 * SPDX-License-Identifier: GPL-2.0-or-later
 *
 * Parts of this file come from xHarbour (source/rtl/errorsys.prg) and were
 * changed for rHarbour in 2026:
 *
 * Copyright 1999 Antonio Linares <alinares@fivetech.com>
 * Copyright 2001 Ron Pinkas <ron@profit-master.com>
 * Copyright 2002 Luiz Rafael Culik <culikr@uol.com.br>
 *
 * They keep the license of xHarbour: the GNU GPL version 2 or any later
 * version, with the special exception of the Harbour Project. See the
 * files LICENSE, LICENSE-EXCEPTION and NOTICE.md.
 */

#include "error.ch"
#include "fileio.ch"
#include "set.ch"

#define LINE_WIDTH  79

/* The alert box of an error: .T. to retry, .F. for the default, NIL to
   quit. Esc does not close the box, as in xHarbour. */
FUNCTION __ErrorAsk( oError, cMessage )

   LOCAL aOptions := { "Quit" }, nChoice

   DO WHILE DispCount() > 0
      DispEnd()
   ENDDO

   IF oError:CanRetry
      AAdd( aOptions, "Retry" )
   ENDIF
   IF oError:CanDefault
      AAdd( aOptions, "Default" )
   ENDIF

   DO WHILE ( nChoice := Alert( cMessage, aOptions ) ) == 0
   ENDDO

   SWITCH aOptions[ nChoice ]
   CASE "Retry"   ; RETURN .T.
   CASE "Default" ; RETURN .F.
   ENDSWITCH

   RETURN NIL

/* Writes the report to the file of SET ERRORLOG. aStack has the levels
   { cModule, cProcedure, nLine } from the place of the error up; lScreen
   adds a dump of the screen. With ADDITIVE the new report goes before the
   old ones. */
FUNCTION __ErrorLog( oError, aStack, lScreen )

   LOCAL aLog := Set( _SET_ERRORLOG )
   LOCAL cFile := aLog[ 1 ], cOld := "", hFile, cScreen

   IF lScreen
      cScreen := SaveScreen()
   ENDIF

   IF aLog[ 2 ] .AND. File( cFile )
      cOld := hb_MemoRead( cFile )
   ENDIF

   hFile := FCreate( cFile, FC_NORMAL )
   IF hFile == F_ERROR .AND. ! Lower( cFile ) == "error.log"
      // The report must not be lost when the chosen file cannot be made.
      cOld := ""
      hFile := FCreate( "error.log", FC_NORMAL )
   ENDIF
   IF hFile == F_ERROR
      RETURN .F.
   ENDIF

   LogSystem( hFile )
   LogSets( hFile, aLog )
   LogAreas( hFile )
   LogError( hFile, oError, aStack )
   LogScreen( hFile, cScreen )
   FWrite( hFile, cOld )
   FClose( hFile )

   RETURN .T.

STATIC PROCEDURE LogSystem( hFile )

   Title( hFile, " rHarbour Error Log ", "-" )
   Item( hFile, "Date", DToC( Date() ) )
   Item( hFile, "Time", Time() )
   Line( hFile )
   Item( hFile, "Application name", hb_ProgName() )
   Item( hFile, "Workstation name", NetName() )
   Item( hFile, "Available memory", Memory( 0 ) )
   Item( hFile, "Current disk", DiskName() )
   Item( hFile, "Current directory", CurDir() )
   Item( hFile, "Free disk space", DiskSpace() )
   Line( hFile )
   Item( hFile, "Operating system", OS() )
   Item( hFile, "rHarbour version", Version() )
   Item( hFile, "Compiler", hb_Compiler() )
   Line( hFile )
   Item( hFile, "Current Area", Select() )
   Line( hFile )

   RETURN

STATIC PROCEDURE LogSets( hFile, aLog )

   LOCAL aSets := { ;
      { "ALTERNATE", _SET_ALTERNATE }, { "ALTFILE", _SET_ALTFILE }, ;
      { "AUTOPEN", _SET_AUTOPEN }, { "AUTORDER", _SET_AUTORDER }, ;
      { "BELL", _SET_BELL }, { "CANCEL", _SET_CANCEL }, ;
      { "COLOR", _SET_COLOR }, { "CONFIRM", _SET_CONFIRM }, ;
      { "CONSOLE", _SET_CONSOLE }, { "CURSOR", _SET_CURSOR }, ;
      { "DATE FORMAT", _SET_DATEFORMAT }, ;
      { "DBFLOCKSCHEME", _SET_DBFLOCKSCHEME }, ;
      { "DECIMALS", _SET_DECIMALS }, { "DEFAULT", _SET_DEFAULT }, ;
      { "DELETED", _SET_DELETED }, { "DELIMCHARS", _SET_DELIMCHARS }, ;
      { "DELIMITERS", _SET_DELIMITERS }, { "DEVICE", _SET_DEVICE }, ;
      { "EPOCH", _SET_EPOCH }, { "ESCAPE", _SET_ESCAPE }, ;
      { "EVENTMASK", _SET_EVENTMASK }, { "EXACT", _SET_EXACT }, ;
      { "EXCLUSIVE", _SET_EXCLUSIVE }, { "EXIT", _SET_EXIT }, ;
      { "EXTRA", _SET_EXTRA }, { "EXTRAFILE", _SET_EXTRAFILE }, ;
      { "FIXED", _SET_FIXED }, { "HARDCOMMIT", _SET_HARDCOMMIT }, ;
      { "INSERT", _SET_INSERT }, { "INTENSITY", _SET_INTENSITY }, ;
      { "LANGUAGE", _SET_LANGUAGE }, { "MARGIN", _SET_MARGIN }, ;
      { "MBLOCKSIZE", _SET_MBLOCKSIZE }, { "MCENTER", _SET_MCENTER }, ;
      { "MESSAGE", _SET_MESSAGE }, { "MFILEEXT", _SET_MFILEEXT }, ;
      { "OPTIMIZE", _SET_OPTIMIZE }, { "PATH", _SET_PATH }, ;
      { "PRINTER", _SET_PRINTER }, { "PRINTFILE", _SET_PRINTFILE }, ;
      { "SCOREBOARD", _SET_SCOREBOARD }, { "SOFTSEEK", _SET_SOFTSEEK }, ;
      { "TYPEAHEAD", _SET_TYPEAHEAD }, { "UNIQUE", _SET_UNIQUE }, ;
      { "WRAP", _SET_WRAP } }
   LOCAL aSet

   Title( hFile, " Environmental Information ", "-" )
   FOR EACH aSet IN aSets
      Item( hFile, "SET " + aSet[ 1 ], Set( aSet[ 2 ] ), .T. )
   NEXT
   Item( hFile, "SET CENTURY", __SetCentury(), .T. )
   Item( hFile, "SET ERRORLOG", aLog[ 1 ] + "," + Text( aLog[ 2 ] ) )
   Line( hFile )

   RETURN

STATIC PROCEDURE LogAreas( hFile )

   LOCAL nOld := Select(), nArea

   Title( hFile, " Detailed Work Area Items ", "-" )
   FOR nArea := 1 TO 600
      IF ! Empty( Alias( nArea ) )
         dbSelectArea( nArea )
         Item( hFile, "Work Area No", nArea )
         Item( hFile, "Alias", Alias() )
         Item( hFile, "Current Recno", RecNo() )
         Item( hFile, "Current Filter", dbFilter() )
         Item( hFile, "Relation Exp.", dbRelation() )
         Item( hFile, "Index Order", IndexOrd() )
         Item( hFile, "Active Key", IndexKey( 0 ) )
         Line( hFile )
      ENDIF
   NEXT
   dbSelectArea( nOld )

   RETURN

STATIC PROCEDURE LogError( hFile, oError, aStack )

   LOCAL aLevel, xArg, cArgs := ""

   IF HB_ISARRAY( oError:Args )
      FOR EACH xArg IN oError:Args
         cArgs += " [" + Str( HB_EnumIndex(), 2 ) + "] = Type: " + ValType( xArg )
         IF xArg != NIL
            cArgs += " Val: " + CStr( xArg )
         ENDIF
      NEXT
   ENDIF

   Title( hFile, " Internal Error Handling Information ", "-" )
   Item( hFile, "Subsystem Call", oError:SubSystem )
   Item( hFile, "System Code", oError:SubCode )
   Item( hFile, "Default Status", oError:CanDefault )
   Item( hFile, "Description", oError:Description )
   Item( hFile, "Operation", oError:Operation )
   Item( hFile, "Arguments", cArgs )
   Item( hFile, "Involved File", oError:FileName )
   Item( hFile, "Dos Error Code", oError:OsCode )
   Line( hFile )

   Line( hFile, " Trace Through:" )
   Line( hFile, "----------------" )
   FOR EACH aLevel IN aStack
      Line( hFile, PadR( aLevel[ 2 ], 21 ) + " : " + Transform( aLevel[ 3 ], "999,999" ) + ;
         " in Module: " + aLevel[ 1 ] )
   NEXT
   Line( hFile )
   Line( hFile )

   RETURN

STATIC PROCEDURE LogScreen( hFile, cScreen )

   LOCAL nCols := MaxCol() + 1, nRow, nCol, nCell, cRow

   IF Empty( cScreen )
      Line( hFile, " Video Screen Dump not available" )
      Line( hFile )
      RETURN
   ENDIF

   nCell := Len( SaveScreen( 0, 0, 0, 0 ) )
   Title( hFile, " Video Screen Dump ", "#" )
   Line( hFile, "+" + Replicate( "-", nCols ) + "+" )
   FOR nRow := 0 TO MaxRow()
      cRow := ""
      FOR nCol := 0 TO nCols - 1
         cRow += SubStr( cScreen, ( nRow * nCols + nCol ) * nCell + 1, 1 )
      NEXT
      Line( hFile, "|" + cRow + "|" )
   NEXT
   Line( hFile, "+" + Replicate( "-", nCols ) + "+" )
   Line( hFile )

   RETURN

STATIC PROCEDURE Title( hFile, cText, cFill )

   Line( hFile, PadC( cText, LINE_WIDTH, cFill ) )
   Line( hFile )

   RETURN

STATIC PROCEDURE Item( hFile, cName, xValue, lOnOff )

   Line( hFile, PadR( cName, 19, "." ) + ": " + Text( xValue, lOnOff ) )

   RETURN

STATIC PROCEDURE Line( hFile, cText )

   FWrite( hFile, iif( cText == NIL, "", cText ) + hb_eol() )

   RETURN

STATIC FUNCTION Text( xValue, lOnOff )

   SWITCH ValType( xValue )
   CASE "C"
   CASE "M" ; RETURN xValue
   CASE "N" ; RETURN LTrim( Str( xValue ) )
   CASE "D" ; RETURN DToC( xValue )
   CASE "L"
      IF lOnOff == .T.
         RETURN iif( xValue, "ON", "OFF" )
      ENDIF
      RETURN iif( xValue, ".T.", ".F." )
   ENDSWITCH

   RETURN ""

// Functions of xHarbour that Harbour keeps in its library xhb: lists of
// values, formatted texts, dumps and traces, background tasks, versions of
// Windows and merging of tables. The ones that touch the system are in
// Rust, rtl/xhb.rs.

#include "common.ch"
#include "dbinfo.ch"
#include "error.ch"
#include "fileio.ch"
#include "hbclass.ch"
#include "set.ch"

STATIC s_lToOutDebug := .T.
STATIC s_lToLogFile := .T.
STATIC s_lEmptyLogFile := .T.
STATIC s_aTasks := {}
STATIC s_nLastTask := 0
STATIC s_nNextTask := 1
STATIC s_lInTask := .F.
STATIC s_nIdle

// ----- values --------------------------------------------------------------

FUNCTION hb_ArrayBlock( aArray, nIndex )

   RETURN {| x | iif( PCount() == 0, aArray[ nIndex ], aArray[ nIndex ] := x ) }

// The room arrays take is up to the memory management here.
FUNCTION ASizeAlloc( aArray, nSize )

   HB_SYMBOL_UNUSED( nSize )

   RETURN aArray

FUNCTION ALenAlloc( aArray )

   RETURN Len( aArray )

FUNCTION IsPointer( x )

   RETURN hb_IsPointer( x )

FUNCTION HDefault( hHash, xValue )

   RETURN hb_HDefault( hHash, xValue )

// All types have their methods here from the start.
FUNCTION ValToObject( xValue )

   RETURN xValue

FUNCTION ValToTimestamp( xValue )

   SWITCH ValType( xValue )
   CASE "T"
      RETURN xValue
   CASE "D"
      RETURN hb_DToT( xValue )
   CASE "C"
      RETURN hb_CToT( xValue )
   CASE "N"
      RETURN hb_NToT( xValue )
   END

   RETURN hb_DToT( ValToDate( xValue ) )

FUNCTION I18N( cText )

   RETURN cText

FUNCTION MethodName( nLevel )

   DEFAULT nLevel TO 0

   RETURN ProcName( nLevel + 1 )

FUNCTION hb_FuncPtr( cName )

   IF ! HB_ISSTRING( cName )
      Throw( ErrorNew( "BASE", EG_ARG, 1606, "HB_FuncPtr", hb_langErrMsg( EG_ARG ), { cName } ) )
   ENDIF
   IF ! hb_IsFunction( cName )
      RETURN 0
   ENDIF

   RETURN &( "@" + cName + "()" )

// hb_Exec( pFunction, oSelf, ... )
FUNCTION hb_Exec( ... )

   LOCAL aParams := hb_AParams()
   LOCAL pFunction

   IF Len( aParams ) == 0 .OR. ! HB_ISPOINTER( aParams[ 1 ] )
      Throw( ErrorNew( "BASE", EG_ARG, 1099, "HB_Exec", hb_langErrMsg( EG_ARG ), aParams ) )
   ENDIF
   pFunction := aParams[ 1 ]
   IF Len( aParams ) < 3
      RETURN hb_ExecFromArray( pFunction, {} )
   ENDIF
   IF aParams[ 2 ] == NIL
      ADel( aParams, 1 )
      ADel( aParams, 1 )
      RETURN hb_ExecFromArray( pFunction, ASize( aParams, Len( aParams ) - 2 ) )
   ENDIF
   aParams[ 1 ] := aParams[ 2 ]
   aParams[ 2 ] := pFunction

   RETURN hb_ExecFromArray( aParams )

// hb_Decode( xValue, xCase1, xResult1, ... [, xDefault] ); the cases can
// be in an array, an array of pairs or a hash.
FUNCTION hb_Decode( ... )

   LOCAL aCases := hb_AParams()
   LOCAL xValue, xDefault, aPair, aList, nAt

   IF Len( aCases ) == 0
      RETURN NIL
   ENDIF
   xValue := aCases[ 1 ]
   ADel( aCases, 1, .T. )
   IF Len( aCases ) == 0
      RETURN EmptyOf( xValue )
   ENDIF

   DO WHILE Len( aCases ) % 2 != 0
      xDefault := ATail( aCases )
      ASize( aCases, Len( aCases ) - 1 )
      IF HB_ISHASH( xDefault )
         aList := {}
         FOR nAt := 1 TO Len( xDefault )
            AAdd( aList, hb_HKeyAt( xDefault, nAt ) )
            AAdd( aList, hb_HValueAt( xDefault, nAt ) )
         NEXT
      ELSEIF HB_ISARRAY( xDefault ) .AND. Len( xDefault ) > 0 .AND. HB_ISARRAY( xDefault[ 1 ] )
         aList := {}
         FOR EACH aPair IN xDefault
            IF HB_ISARRAY( aPair )
               AAdd( aList, aPair[ 1 ] )
               AAdd( aList, aPair[ 2 ] )
            ELSE
               AAdd( aList, aPair )
            ENDIF
         NEXT
      ELSEIF HB_ISARRAY( xDefault )
         aList := AClone( xDefault )
      ELSE
         EXIT
      ENDIF
      aCases := aList
      xDefault := NIL
   ENDDO

   FOR nAt := 1 TO Len( aCases ) STEP 2
      IF aCases[ nAt ] == xValue
         RETURN aCases[ nAt + 1 ]
      ENDIF
   NEXT

   RETURN xDefault

FUNCTION hb_DecodeOrEmpty( ... )

   LOCAL aParams := hb_AParams()
   LOCAL xResult := hb_ExecFromArray( "hb_Decode", aParams )

   RETURN iif( xResult == NIL .AND. Len( aParams ) > 0, EmptyOf( aParams[ 1 ] ), xResult )

STATIC FUNCTION EmptyOf( xValue )

   SWITCH ValType( xValue )
   CASE "C"
   CASE "M"
      RETURN ""
   CASE "D"
      RETURN SToD( "" )
   CASE "T"
      RETURN hb_DToT( SToD( "" ) )
   CASE "L"
      RETURN .F.
   CASE "N"
      RETURN 0
   CASE "B"
      RETURN {|| NIL }
   CASE "A"
      RETURN {}
   CASE "H"
      RETURN Hash()
   END

   RETURN NIL

// ----- formatted text ------------------------------------------------------

// sprintf( cFormat, ... ): %[+][0][width[.decimals]]d|i|l|u|f|c|s and %%,
// \t \n \r and \\.
FUNCTION sprintf( ... )

   LOCAL aParams := hb_AParams()
   LOCAL cFormat := iif( Len( aParams ) > 0 .AND. HB_ISSTRING( aParams[ 1 ] ), aParams[ 1 ], "" )
   LOCAL cResult := "", cChar, cWidth, cNumber
   LOCAL nAt := 1, nParam := 2
   LOCAL lSign, lZero, nWidth, nDec, xValue

   DO WHILE nAt <= Len( cFormat )
      cChar := SubStr( cFormat, nAt++, 1 )
      IF cChar == "\"
         cChar := SubStr( cFormat, nAt++, 1 )
         SWITCH cChar
         CASE "t"
            cResult += Space( 4 )
            EXIT
         CASE "n"
            cResult += Chr( 13 )
            EXIT
         CASE "r"
            cResult += Chr( 10 )
            EXIT
         DEFAULT
            cResult += cChar
         END
      ELSEIF cChar == "%"
         lSign := lZero := .F.
         cWidth := ""
         DO WHILE ( cChar := SubStr( cFormat, nAt++, 1 ) ) $ "+0123456789." .AND. ! Empty( cChar )
            IF cChar == "+"
               lSign := .T.
            ELSEIF cChar == "0" .AND. cWidth == ""
               lZero := .T.
            ELSE
               cWidth += cChar
            ENDIF
         ENDDO
         nWidth := Int( Val( cWidth ) )
         nDec := iif( "." $ cWidth, Val( SubStr( cWidth, At( ".", cWidth ) + 1 ) ), 0 )
         SWITCH cChar
         CASE "u"
         CASE "d"
         CASE "i"
         CASE "l"
         CASE "f"
            xValue := iif( nParam <= Len( aParams ), aParams[ nParam ], 0 )
            nParam++
            DEFAULT xValue TO 0
            IF cChar == "u"
               xValue := Abs( xValue )
            ENDIF
            cNumber := iif( nWidth == 0, LTrim( Str( xValue ) ), Str( xValue, nWidth, nDec ) )
            IF lZero
               IF "-" $ cNumber
                  cNumber := "-" + SubStr( StrTran( cNumber, "-", " " ), 2 )
               ENDIF
               cNumber := StrTran( cNumber, " ", "0" )
            ENDIF
            IF lSign .AND. ! Left( cNumber, 1 ) == "-"
               cNumber := "+" + iif( nWidth == 0, cNumber, SubStr( cNumber, 2 ) )
            ENDIF
            cResult += cNumber
            EXIT
         CASE "c"
         CASE "s"
            xValue := CStr( iif( nParam <= Len( aParams ), aParams[ nParam ], NIL ) )
            nParam++
            cResult += iif( nWidth == 0, xValue, PadL( xValue, nWidth ) )
            EXIT
         DEFAULT
            cResult += cChar
         END
      ELSE
         cResult += cChar
      ENDIF
   ENDDO

   RETURN cResult

// ----- dumps and traces ----------------------------------------------------

PROCEDURE __OutDebug( ... )

   LOCAL xValue

   FOR EACH xValue IN hb_AParams()
      hb_OutDebug( hb_DumpVar( xValue ) )
   NEXT

   RETURN

// The debugger of Windows needs no window with a name.
FUNCTION hb_OutDebugName( cName )

   HB_SYMBOL_UNUSED( cName )

   RETURN .F.

FUNCTION hb_ToOutDebugOnOff( lOn )

   LOCAL lOld := s_lToOutDebug

   IF HB_ISLOGICAL( lOn )
      s_lToOutDebug := lOn
   ENDIF

   RETURN lOld

PROCEDURE hb_ToOutDebug( ... )

   IF s_lToOutDebug
      hb_OutDebug( hb_ExecFromArray( "sprintf", hb_AParams() ) )
   ENDIF

   RETURN

FUNCTION hb_ToLogFileOnOff( lOn )

   LOCAL lOld := s_lToLogFile

   IF HB_ISLOGICAL( lOn )
      s_lToLogFile := lOn
   ENDIF

   RETURN lOld

FUNCTION hb_EmptyLogFileOnOff( lOn )

   LOCAL lOld := s_lEmptyLogFile

   IF HB_ISLOGICAL( lOn )
      s_lEmptyLogFile := lOn
   ENDIF

   RETURN lOld

// hb_ToLogFile( [cFile], cFormat, ... )
PROCEDURE hb_ToLogFile( ... )

   LOCAL aParams := hb_AParams()
   LOCAL cFile, nHandle

   IF ! s_lToLogFile .OR. Len( aParams ) == 0
      RETURN
   ENDIF
   cFile := aParams[ 1 ]
   DEFAULT cFile TO "logfile.log"
   ADel( aParams, 1, .T. )
   IF s_lEmptyLogFile
      s_lEmptyLogFile := .F.
      FClose( FCreate( cFile ) )
   ENDIF
   IF ( nHandle := OpenToAppend( cFile ) ) != F_ERROR
      FWrite( nHandle, hb_ExecFromArray( "sprintf", aParams ) + hb_eol() )
      FClose( nHandle )
   ENDIF

   RETURN

STATIC FUNCTION OpenToAppend( cFile )

   LOCAL nHandle

   IF ! File( cFile )
      FClose( FCreate( cFile ) )
   ENDIF
   IF ( nHandle := FOpen( cFile, FO_READWRITE + FO_SHARED ) ) != F_ERROR
      FSeek( nHandle, 0, FS_END )
   ENDIF

   RETURN nHandle

FUNCTION xhb_SetTrace( ... )

   RETURN SetWith( _SET_TRACE, hb_AParams() )

FUNCTION xhb_SetTraceFile( ... )

   RETURN SetWith( _SET_TRACEFILE, hb_AParams() )

FUNCTION xhb_SetTraceStack( ... )

   RETURN SetWith( _SET_TRACESTACK, hb_AParams() )

STATIC FUNCTION SetWith( nSet, aParams )

   SWITCH Len( aParams )
   CASE 0
      RETURN Set( nSet )
   CASE 1
      RETURN Set( nSet, aParams[ 1 ] )
   END

   RETURN Set( nSet, aParams[ 1 ], aParams[ 2 ] )

FUNCTION TraceLog( ... )

   LOCAL cText := ""
   LOCAL nStack := Set( _SET_TRACESTACK )
   LOCAL nLevel, nHandle, xParam

   IF ! Set( _SET_TRACE )
      RETURN .T.
   ENDIF

   IF nStack > 0
      cText += "[" + ProcFile( 1 ) + "->" + ProcName( 1 ) + "] (" + hb_NToS( ProcLine( 1 ) ) + ")"
   ENDIF
   IF nStack > 1 .AND. ! ProcName( 2 ) == ""
      cText += " Called from: " + hb_eol()
      nLevel := 2
      DO WHILE ! ProcName( nLevel ) == ""
         cText += Space( 30 ) + ProcFile( nLevel ) + "->" + ProcName( nLevel ) + ;
            "(" + hb_NToS( ProcLine( nLevel ) ) + ")" + hb_eol()
         nLevel++
      ENDDO
   ELSE
      cText += hb_eol()
   ENDIF
   FOR EACH xParam IN hb_AParams()
      cText += "Type: " + ValType( xParam ) + " >>>" + CStr( xParam ) + "<<<" + hb_eol()
   NEXT

   IF ( nHandle := OpenToAppend( Set( _SET_TRACEFILE ) ) ) != F_ERROR
      FWrite( nHandle, cText + hb_eol() )
      FClose( nHandle )
   ENDIF

   RETURN .T.

FUNCTION hb_DumpVar( xValue, lRecursive, nMaxLevel )

   DEFAULT lRecursive TO .F.
   DEFAULT nMaxLevel TO 0

   RETURN DumpValue( xValue, lRecursive, 0, 1, nMaxLevel )

STATIC FUNCTION DumpValue( xValue, lRecursive, nIndent, nLevel, nMaxLevel )

   LOCAL cPad := Space( nIndent )
   LOCAL cText := "", cHead

   IF nMaxLevel > 0 .AND. nLevel > nMaxLevel
      RETURN DumpText( xValue )
   ENDIF

   SWITCH ValType( xValue )
   CASE "O"
      cHead := cPad + " +- "
      cText := cPad + "<" + xValue:ClassName + " Object>" + hb_eol() + cPad + " | " + hb_eol()
      cText += cHead + "PRIVATE/HIDDEN:" + hb_eol()
      cText += DumpMembers( xValue, HB_OO_CLSTP_HIDDEN, lRecursive, nIndent, nLevel, nMaxLevel )
      cText += cHead + "PROTECTED:" + hb_eol()
      cText += DumpMembers( xValue, HB_OO_CLSTP_PROTECTED, lRecursive, nIndent, nLevel, nMaxLevel )
      cText += cHead + "EXPORTED/VISIBLE/PUBLIC:" + hb_eol()
      cText += DumpMembers( xValue, HB_OO_CLSTP_EXPORTED, lRecursive, nIndent, nLevel, nMaxLevel )
      cText += cHead + "PUBLISHED:" + hb_eol()
      cText += DumpMembers( xValue, HB_OO_CLSTP_PUBLISHED, lRecursive, nIndent, nLevel, nMaxLevel )
      cText += cPad + " +----------->" + hb_eol()
      EXIT
   CASE "A"
      IF nLevel == 1
         cText := cPad + "Type='A' -> { Array of " + hb_NToS( Len( xValue ) ) + " Items }" + hb_eol()
      ENDIF
      cText += DumpItems( xValue, .F., lRecursive, nIndent, nLevel, nMaxLevel )
      EXIT
   CASE "H"
      IF nLevel == 1
         cText := cPad + "Type='H' -> { Hash of " + hb_NToS( Len( xValue ) ) + " Items }" + hb_eol()
      ENDIF
      cText += DumpItems( xValue, .T., lRecursive, nIndent, nLevel, nMaxLevel )
      EXIT
   DEFAULT
      cText := cPad + DumpText( xValue ) + hb_eol()
   END

   RETURN cText

STATIC FUNCTION DumpItems( xList, lHash, lRecursive, nIndent, nLevel, nMaxLevel )

   LOCAL cPad := Space( nIndent )
   LOCAL nItems := Len( xList )
   LOCAL cText := cPad + "{" + hb_eol()
   LOCAL nItem, cKey, xItem

   FOR nItem := 1 TO nItems
      IF lHash
         cKey := LTrim( DumpText( hb_HKeyAt( xList, nItem ) ) )
         xItem := hb_HValueAt( xList, nItem )
      ELSE
         cKey := StrZero( nItem, Len( hb_NToS( nItems ) ) )
         xItem := xList[ nItem ]
      ENDIF
      cText += cPad + " [" + cKey + "] => " + DumpText( xItem )
      IF lRecursive .AND. ValType( xItem ) $ "AOH"
         cText += hb_eol() + DumpValue( xItem, lRecursive, nIndent + 3, nLevel + 1, nMaxLevel )
         IF Right( cText, Len( hb_eol() ) ) == hb_eol()
            cText := Left( cText, Len( cText ) - Len( hb_eol() ) )
         ENDIF
      ENDIF
      cText += iif( nItem < nItems, ", ", "" ) + hb_eol()
   NEXT

   RETURN cText + cPad + "}" + hb_eol()

STATIC FUNCTION DumpMembers( oObject, nScope, lRecursive, nIndent, nLevel, nMaxLevel )

   LOCAL cPad := Space( nIndent )
   LOCAL cText := ""
   LOCAL lOldScope := __SetClassScope( .F. )
   LOCAL aMethods := __objGetMsgFullList( oObject, .F., HB_MSGLISTALL, nScope )
   LOCAL aData := __objGetValueFullList( oObject, NIL, nScope )
   LOCAL aMember, xValue

   __SetClassScope( lOldScope )
   IF Len( aData ) > 0
      cText += cPad + " |  +- >> Begin Data    ------" + hb_eol()
      FOR EACH aMember IN aData
         xValue := aMember[ HB_OO_DATA_VALUE ]
         cText += cPad + " |  +- " + PadR( aMember[ HB_OO_DATA_SYMBOL ], 20 ) + " [" + ;
            KindText( aMember[ HB_OO_DATA_TYPE ] ) + "] [" + ScopeText( aMember[ HB_OO_DATA_SCOPE ] ) + ;
            "] " + ValType( xValue ) + " => " + DumpText( xValue ) + hb_eol()
         IF lRecursive .AND. ValType( xValue ) $ "AO"
            cText += DumpValue( xValue, lRecursive, nIndent + 3, nLevel + 1, nMaxLevel ) + hb_eol()
         ENDIF
      NEXT
      cText += cPad + " |  +- >> End   Data    ------" + hb_eol() + cPad + " |   " + hb_eol()
   ENDIF
   IF Len( aMethods ) > 0
      cText += cPad + " |  +- >> Begin Methods ------" + hb_eol()
      FOR EACH aMember IN aMethods
         cText += cPad + " |  +- " + PadR( aMember[ HB_OO_DATA_SYMBOL ], 20 ) + " [" + ;
            KindText( aMember[ HB_OO_DATA_TYPE ] ) + "] [" + ScopeText( aMember[ HB_OO_DATA_SCOPE ] ) + ;
            "] " + hb_eol()
      NEXT
      cText += cPad + " |  +- >> End   Methods ------" + hb_eol() + cPad + " |     " + hb_eol()
   ENDIF

   RETURN iif( Empty( cText ), cPad + " | " + hb_eol(), cText )

STATIC FUNCTION ScopeText( nScope )

   LOCAL cText := ""
   LOCAL cName

   FOR EACH cName IN { "Ex", "Pu", "Pr", "Hi", "Ct", "Ro", "Sh", "Cl", "Su" }
      IF hb_bitTest( nScope, HB_EnumIndex() - 1 )
         cText += iif( Empty( cText ), "", "," ) + cName
      ENDIF
   NEXT

   RETURN PadR( cText, 18 )

STATIC FUNCTION KindText( nKind )

   LOCAL aNames := { "Method", "Data", "Clsdata", "Inline", "Virtual", "Super", "OnError", ;
      "Destructor", "Property", "MsgPrp", "ClsPrp" }

   RETURN PadR( iif( nKind < Len( aNames ), aNames[ nKind + 1 ], "" ), 7 )

STATIC FUNCTION DumpText( xValue )

   RETURN iif( HB_ISSTRING( xValue ), '"' + xValue + '"', CStr( xValue ) )

// ----- background tasks ----------------------------------------------------

// The tasks run while the program waits for a key (SET BACKGROUND TASKS
// ON) and in hb_BackgroundRun(); a row is { nId, xBlock, nWait, lActive,
// nLastRun }.
FUNCTION hb_BackgroundAdd( xBlock, nWait, lActive )

   IF ! HB_ISBLOCK( xBlock ) .AND. ! HB_ISARRAY( xBlock )
      RETURN -1
   ENDIF
   IF ! HB_ISNUMERIC( nWait )
      nWait := 0
   ENDIF
   IF ! HB_ISLOGICAL( lActive )
      lActive := .T.
   ENDIF
   s_nLastTask := iif( Len( s_aTasks ) == 0, 1, s_nLastTask + 1 )
   AAdd( s_aTasks, { s_nLastTask, xBlock, nWait, lActive, hb_MilliSeconds() } )
   IF s_nIdle == NIL
      s_nIdle := hb_IdleAdd( {|| BackgroundStep( .F. ) } )
   ENDIF

   RETURN s_nLastTask

FUNCTION hb_BackgroundDel( nId )

   LOCAL nAt := AScan( s_aTasks, {| aTask | aTask[ 1 ] == nId } )
   LOCAL xBlock

   IF nAt > 0
      xBlock := s_aTasks[ nAt, 2 ]
      ADel( s_aTasks, nAt, .T. )
      IF Len( s_aTasks ) == 0
         hb_IdleDel( s_nIdle )
         s_nIdle := NIL
      ENDIF
   ENDIF

   RETURN xBlock

FUNCTION hb_BackgroundActive( nId, lActive )

   LOCAL nAt := AScan( s_aTasks, {| aTask | aTask[ 1 ] == nId } )
   LOCAL lOld := .F.

   IF nAt > 0
      lOld := s_aTasks[ nAt, 4 ]
      s_aTasks[ nAt, 4 ] := ! HB_ISLOGICAL( lActive ) .OR. lActive
   ENDIF

   RETURN lOld

FUNCTION hb_BackgroundTime( nId, nWait )

   LOCAL nAt := AScan( s_aTasks, {| aTask | aTask[ 1 ] == nId } )
   LOCAL nOld := 0

   IF nAt > 0
      nOld := s_aTasks[ nAt, 3 ]
      s_aTasks[ nAt, 3 ] := iif( HB_ISNUMERIC( nWait ), nWait, 1000 )
   ENDIF

   RETURN nOld

PROCEDURE hb_BackgroundRun( nId )

   IF HB_ISNUMERIC( nId )
      BackgroundSingle( nId )
   ELSE
      BackgroundStep( .F. )
   ENDIF

   RETURN

PROCEDURE hb_BackgroundRunForced( nId )

   IF HB_ISNUMERIC( nId )
      BackgroundSingle( nId )
   ELSE
      BackgroundStep( .T. )
   ENDIF

   RETURN

PROCEDURE hb_BackgroundReset()

   IF s_nNextTask > Len( s_aTasks )
      s_nNextTask := 1
   ENDIF

   RETURN

STATIC PROCEDURE BackgroundSingle( nId )

   LOCAL nAt := AScan( s_aTasks, {| aTask | aTask[ 1 ] == nId } )

   IF nAt > 0 .AND. ! s_lInTask
      BackgroundEval( s_aTasks[ nAt ] )
   ENDIF

   RETURN

// One task in a step; behind the last one an empty step, as in xHarbour.
STATIC PROCEDURE BackgroundStep( lForced )

   LOCAL aTask

   IF s_lInTask .OR. ! ( lForced .OR. Set( _SET_BACKGROUNDTASKS ) )
      RETURN
   ENDIF
   IF s_nNextTask > Len( s_aTasks )
      s_nNextTask := 1
      RETURN
   ENDIF
   aTask := s_aTasks[ s_nNextTask++ ]
   IF aTask[ 4 ] .AND. hb_MilliSeconds() - aTask[ 5 ] >= aTask[ 3 ]
      BackgroundEval( aTask )
      aTask[ 5 ] := hb_MilliSeconds()
   ENDIF

   RETURN

STATIC PROCEDURE BackgroundEval( aTask )

   s_lInTask := .T.
   TRY
      IF HB_ISBLOCK( aTask[ 2 ] )
         Eval( aTask[ 2 ] )
      ELSE
         hb_ExecFromArray( aTask[ 2 ] )
      ENDIF
   FINALLY
      s_lInTask := .F.
   END

   RETURN

// ----- system --------------------------------------------------------------

STATIC FUNCTION IsWindows( nMajor, nMinor )

   LOCAL aVersion := OS_VersionInfo()

   RETURN ! aVersion == NIL .AND. aVersion[ 1 ] == nMajor .AND. aVersion[ 2 ] == nMinor

STATIC FUNCTION IsWindowsFrom( nMajor, nMinor )

   LOCAL aVersion := OS_VersionInfo()

   RETURN ! aVersion == NIL .AND. ;
      ( aVersion[ 1 ] > nMajor .OR. ( aVersion[ 1 ] == nMajor .AND. aVersion[ 2 ] >= nMinor ) )

FUNCTION OS_IsWinNT()

   RETURN ! OS_VersionInfo() == NIL

FUNCTION OS_IsWin9x()

   RETURN .F.

FUNCTION OS_IsWin95()

   RETURN .F.

FUNCTION OS_IsWin98()

   RETURN .F.

FUNCTION OS_IsWinME()

   RETURN .F.

FUNCTION OS_IsWinNT351()

   RETURN .F.

FUNCTION OS_IsWinNT4()

   RETURN .F.

FUNCTION OS_IsWin2000()

   RETURN IsWindows( 5, 0 )

FUNCTION OS_IsWinXP()

   RETURN IsWindows( 5, 1 )

FUNCTION OS_IsWin2003()

   RETURN IsWindows( 5, 2 )

FUNCTION OS_IsWinVista()

   RETURN IsWindows( 6, 0 )

FUNCTION OS_IsWin7()

   RETURN IsWindows( 6, 1 )

FUNCTION OS_IsWin8()

   RETURN IsWindows( 6, 2 )

FUNCTION OS_IsWin81()

   RETURN IsWindows( 6, 3 )

FUNCTION OS_IsWin2000_Or_Later()

   RETURN IsWindowsFrom( 5, 0 )

FUNCTION OS_IsWinXP_Or_Later()

   RETURN IsWindowsFrom( 5, 1 )

FUNCTION OS_IsWinVista_Or_Later()

   RETURN IsWindowsFrom( 6, 0 )

// QueryRegistry( nRoot, cKey, cEntry, xValue, [lSet] ): whether the entry
// has the value, with lSet after writing it.
FUNCTION QueryRegistry( nRoot, cKey, cEntry, xValue, lSet )

   LOCAL xOld := GetRegistry( nRoot, cKey, cEntry )
   LOCAL lSame := ValType( xOld ) == ValType( xValue ) .AND. xOld == xValue

   DEFAULT lSet TO .F.
   IF ! lSame .AND. lSet
      lSame := SetRegistry( nRoot, cKey, cEntry, xValue )
   ENDIF

   RETURN lSame

// Whether Windows is set not to cache shared tables of other computers;
// with lSet it writes the settings, which needs an administrator.
FUNCTION OS_NetRegOk( lSet, lVista )

   LOCAL cServices := "System\CurrentControlSet\Services\"
   LOCAL cServer := cServices + "LanmanServer\Parameters"
   LOCAL cClient := cServices + "LanmanWorkStation\Parameters"
   LOCAL aEntries, aEntry

   DEFAULT lSet TO .F.
   DEFAULT lVista TO .T.
   IF ! OS_IsWinNT() .OR. ( ! lVista .AND. OS_IsWinVista_Or_Later() )
      RETURN .T.
   ENDIF
   lSet := lSet .AND. OS_IsUserAnAdmin()

   aEntries := { ;
      { cServer, "CachedOpenLimit", 0 }, ;
      { cServer, "EnableOpLocks", 0 }, ;
      { cServer, "EnableOpLockForceClose", 1 }, ;
      { cServer, "SharingViolationDelay", 0 }, ;
      { cServer, "SharingViolationRetries", 0 } }
   IF OS_IsWinVista_Or_Later()
      AAdd( aEntries, { cServer, "SMB2", 0 } )
   ENDIF
   AAdd( aEntries, { cClient, "UseOpportunisticLocking", 0 } )
   AAdd( aEntries, { cClient, "EnableOpLocks", 0 } )
   AAdd( aEntries, { cClient, "EnableOpLockForceClose", 1 } )
   AAdd( aEntries, { cClient, "UtilizeNtCaching", 0 } )
   AAdd( aEntries, { cClient, "UseLockReadUnlock", 0 } )
   AAdd( aEntries, { cServices + "MRXSmb\Parameters", "OpLocksDisabled", 1 } )

   FOR EACH aEntry IN aEntries
      IF ! QueryRegistry( 0, aEntry[ 1 ], aEntry[ 2 ], aEntry[ 3 ], lSet )
         RETURN .F.
      ENDIF
   NEXT

   RETURN .T.

// It looked for faulty drivers of Windows 95.
FUNCTION OS_NetVRedirOk( nResult )

   nResult := 0

   RETURN .T.

FUNCTION hb_CmdArgArgV()

   RETURN hb_argv( 0 )

FUNCTION hb_VMMode()

   RETURN 2

FUNCTION hb_MultiThread()

   RETURN .F.

FUNCTION hb_BuildInfo( nItem )

   LOCAL cVersion := Version()
   LOCAL aParts := hb_ATokens( SubStr( cVersion, RAt( " ", cVersion ) + 1 ), "." )
   LOCAL aInfo := Array( 34 )

   AFill( aInfo, .F. )
   aInfo[ 1 ] := Val( aParts[ 1 ] )
   aInfo[ 2 ] := iif( Len( aParts ) > 1, Val( aParts[ 2 ] ), 0 )
   aInfo[ 3 ] := iif( Len( aParts ) > 2, Val( aParts[ 3 ] ), 0 )
   aInfo[ 4 ] := "rHarbour"
   aInfo[ 5 ] := cVersion
   aInfo[ 6 ] := 0
   aInfo[ 7 ] := hb_Compiler()
   aInfo[ 8 ] := OS()
   aInfo[ 9 ] := hb_BuildDate()
   AFill( aInfo, "", 10, 6 )
   aInfo[ 16 ] := aInfo[ 17 ] := aInfo[ 19 ] := .T.
   aInfo[ 29 ] := 63
   aInfo[ 31 ] := hb_VMMode()
   aInfo[ 32 ] := hb_LangSelect()
   aInfo[ 33 ] := 0
   aInfo[ 34 ] := {}

   IF HB_ISNUMERIC( nItem )
      RETURN iif( nItem >= 1 .AND. nItem <= Len( aInfo ), aInfo[ nItem ], NIL )
   ENDIF

   RETURN aInfo

// There are no threads that could share the console.
PROCEDURE HBConsoleLock()

   RETURN

PROCEDURE HBConsoleUnlock()

   RETURN

FUNCTION gtProcessMessages()

   RETURN NextKey()

PROCEDURE gtPasteClipboard()

   hb_KeyPut( gtGetClipboard() )

   RETURN

// Locks do not wait here without being told to.
FUNCTION DisableWaitLocks( lDisable )

   HB_SYMBOL_UNUSED( lDisable )

   RETURN .F.

// ----- names xhb_* of Harbour ----------------------------------------------

FUNCTION xhb_ADel( aArray, nAt, lShrink )

   RETURN ADel( aArray, nAt, lShrink )

FUNCTION xhb_AIns( ... )

   RETURN hb_ExecFromArray( "AIns", hb_AParams() )

FUNCTION xhb_AllTrim( cText, lWhite )

   RETURN AllTrim( cText, lWhite )

FUNCTION xhb_Trim( cText, lWhite )

   RETURN RTrim( cText, lWhite )

FUNCTION xhb_RTrim( cText, lWhite )

   RETURN RTrim( cText, lWhite )

FUNCTION xhb_BitAnd( ... )

   RETURN hb_ExecFromArray( "hb_bitAnd", hb_AParams() )

FUNCTION xhb_BitOr( ... )

   RETURN hb_ExecFromArray( "hb_bitOr", hb_AParams() )

FUNCTION xhb_BitXor( ... )

   RETURN hb_ExecFromArray( "hb_bitXor", hb_AParams() )

FUNCTION xhb_CopyFile( cSource, cTarget, bBlock )

   RETURN __CopyFile( cSource, cTarget, bBlock )

FUNCTION xhb_MemoWrit( cFile, cText, lEof )

   RETURN MemoWrit( cFile, cText, lEof )

FUNCTION xhb_MemoEdit( ... )

   RETURN hb_ExecFromArray( "MemoEdit", hb_AParams() )

FUNCTION xhb_SaveScreen( ... )

   RETURN hb_ExecFromArray( "SaveScreen", hb_AParams() )

PROCEDURE xhb_RestScreen( ... )

   hb_ExecFromArray( "RestScreen", hb_AParams() )

   RETURN

PROCEDURE xhb__Keyboard( ... )

   hb_ExecFromArray( "__Keyboard", hb_AParams() )

   RETURN

FUNCTION xhb_Inkey( ... )

   RETURN hb_ExecFromArray( "Inkey", hb_AParams() )

// Inkey() gives the codes of xHarbour from the start.
FUNCTION xhb_KeyTrans( nKey )

   RETURN nKey

FUNCTION xhb_NetName( nWhat )

   RETURN iif( HB_ISNUMERIC( nWhat ) .AND. nWhat == 1, hb_UserName(), NetName() )

FUNCTION xhb_ErrorNew( ... )

   RETURN hb_ExecFromArray( "ErrorNew", hb_AParams() )

PROCEDURE xhb_ErrorSys()

   ErrorSys()

   RETURN

// ----- tables --------------------------------------------------------------

FUNCTION dbImport( xSource )

   RETURN dbMerge( xSource )

// Appends the records of a file or a work area to the current table by
// the names of fields; types are converted.
FUNCTION dbMerge( xSource, lAppend )

   LOCAL nTarget := Select()
   LOCAL nSource, nRecNo, nField, nFrom, cType
   LOCAL aPlan := {}, aStep
   LOCAL aSource, lOpened := .F.

   DEFAULT lAppend TO .F.
   IF LastRec() > 0 .AND. ! lAppend
      RETURN .F.
   ENDIF
   IF HB_ISSTRING( xSource )
      dbUseArea( .T., NIL, xSource, "MergeSource", .F. )
      nSource := Select()
      lOpened := .T.
      dbSelectArea( nTarget )
   ELSEIF HB_ISNUMERIC( xSource )
      nSource := xSource
   ELSE
      RETURN .F.
   ENDIF

   aSource := ( nSource )->( dbStruct() )
   FOR nField := 1 TO FCount()
      cType := ValType( FieldGet( nField ) )
      nFrom := AScan( aSource, {| aField | aField[ 1 ] == FieldName( nField ) } )
      IF nFrom > 0
         AAdd( aPlan, { nField, nFrom, iif( cType == "M", "C", cType ) } )
      ENDIF
   NEXT

   nRecNo := ( nSource )->( RecNo() )
   ( nSource )->( dbGoTop() )
   DO WHILE ! ( nSource )->( Eof() )
      dbAppend()
      FOR EACH aStep IN aPlan
         MergeField( aStep, ( nSource )->( FieldGet( aStep[ 2 ] ) ) )
      NEXT
      ( nSource )->( dbSkip() )
   ENDDO
   ( nSource )->( dbGoto( nRecNo ) )

   IF lOpened
      ( nSource )->( dbCloseArea() )
      dbSelectArea( nTarget )
   ENDIF

   RETURN .T.

STATIC PROCEDURE MergeField( aStep, xValue )

   LOCAL cType := ValType( xValue )

   IF ! iif( cType == "M", "C", cType ) == aStep[ 3 ]
      BEGIN SEQUENCE WITH {| oError | Break( oError ) }
         FieldPut( aStep[ 1 ], ValToType( xValue, aStep[ 3 ] ) )
      END SEQUENCE
      RETURN
   ENDIF
   FieldPut( aStep[ 1 ], xValue )

   RETURN

// Lets the user change the structure of a table in Browse() and converts
// the records; the old table stays as a backup.
FUNCTION dbModifyStructure( cFile )

   LOCAL nOldArea := Select()
   LOCAL cStamp := "." + SubStr( DToS( Date() ), 3 ) + "." + StrTran( Left( Time(), 5 ), ":", "." )
   LOCAL cDir, cName, cExt, cBackup, cNew, cStruct
   LOCAL nSource, nTarget, oError
   LOCAL lDone := .F.

   BEGIN SEQUENCE WITH {| oError | Break( oError ) }
      dbUseArea( .T., NIL, cFile, "ModifySource", .F. )
      nSource := Select()
      cFile := dbInfo( DBI_FULLPATH )
      hb_FNameSplit( cFile, @cDir, @cName, @cExt )
      cBackup := cDir + cName + ".bak" + cStamp + cExt
      cStruct := cDir + cName + ".str" + cStamp + cExt
      cNew := cDir + cName + ".new" + cStamp + cExt

      __dbCopyXStruct( cStruct )
      dbUseArea( .T., NIL, cStruct, "NewStructure", .F. )
      Browse( 0, 0, Min( 20, MaxRow() - 1 ), Min( MaxCol() - 30, 50 ) )
      __dbPack()
      dbCloseArea()

      dbSelectArea( 0 )
      __dbCreate( cNew, cStruct, NIL, .T., "NEW_MODIFIED" )
      nTarget := Select()
      lDone := dbImport( nSource )
      ( nTarget )->( dbCloseArea() )
      ( nSource )->( dbCloseArea() )

      IF lDone
         lDone := FRename( cFile, cBackup ) != F_ERROR
         IF lDone .AND. FRename( cNew, cFile ) == F_ERROR
            lDone := .F.
            IF FRename( cBackup, cFile ) == F_ERROR
               oError := ErrorNew( "DBCMD", 26, 1101, cFile, "Rename error", { cNew, cBackup } )
            ENDIF
         ENDIF
      ENDIF
   RECOVER
      lDone := .F.
   END SEQUENCE

   dbSelectArea( nOldArea )
   IF oError != NIL
      Throw( oError )
   ENDIF

   RETURN lDone

// DBF2Text( [bWhile], [bFor], [aFields], [cDelimiter], nHandle,
// [cSeparator], nCount, [cCodepage] ): writes records as delimited text.
PROCEDURE DBF2Text( bWhile, bFor, aFields, cDelimiter, nHandle, cSeparator, nCount, cCodepage )

   LOCAL aPlaces := {}
   LOCAL cLine, nPlace, xField, cField, lWrite

   IF ! Used()
      Throw( ErrorNew( "DBCMD", EG_NOTABLE, 2001, "COPY TO", "Workarea not in use" ) )
   ENDIF
   IF ! HB_ISNUMERIC( nHandle ) .OR. nHandle == 0
      Throw( ErrorNew( "DBCMD", EG_ARG, 2019, "DBF2TEXT", hb_langErrMsg( EG_ARG ) ) )
   ENDIF
   DEFAULT cDelimiter TO '"'
   DEFAULT cSeparator TO ","
   IF ! HB_ISNUMERIC( nCount )
      nCount := 0
   ENDIF
   IF Empty( aFields )
      aFields := Array( FCount() )
      AFields( aFields )
   ENDIF
   FOR EACH cField IN aFields
      IF HB_ISSTRING( cField ) .AND. ( nPlace := FieldPos( cField ) ) > 0
         AAdd( aPlaces, nPlace )
      ENDIF
   NEXT

   DO WHILE nCount != 0 .AND. ( bWhile == NIL .OR. Eval( bWhile ) ) .AND. ! Eof() .AND. ! Bof()
      IF bFor == NIL .OR. Eval( bFor )
         cLine := ""
         lWrite := .F.
         FOR EACH nPlace IN aPlaces
            IF lWrite
               cLine += cSeparator
            ENDIF
            xField := FieldGet( nPlace )
            lWrite := .T.
            SWITCH ValType( xField )
            CASE "C"
               xField := StrTran( RTrim( xField ), Left( cDelimiter, 1 ), "\" + Left( cDelimiter, 1 ) )
               IF HB_ISSTRING( cCodepage )
                  xField := hb_Translate( xField, NIL, cCodepage )
               ENDIF
               cLine += cDelimiter + xField + cDelimiter
               EXIT
            CASE "D"
               cLine += DToS( xField )
               EXIT
            CASE "L"
               cLine += iif( xField, "T", "F" )
               EXIT
            CASE "N"
               cLine += LTrim( Str( xField ) )
               EXIT
            DEFAULT
               lWrite := .F.
            END
         NEXT
         FWrite( nHandle, cLine + Chr( 13 ) + Chr( 10 ) )
      ENDIF
      IF nCount != -1
         nCount--
      ENDIF
      dbSkip()
   ENDDO
   FWrite( nHandle, Chr( 26 ) )

   RETURN

// --- Errors ---------------------------------------------------------------

// The file of the error report and whether it is appended to; the same as
// SET ERRORLOG TO … ADDITIVE. Returns the former two.
FUNCTION xhb_ErrorLog( cErrorLog, lErrorLogAppend )

   LOCAL aOld := Set( _SET_ERRORLOG )

   IF HB_ISSTRING( cErrorLog ) .OR. HB_ISLOGICAL( lErrorLogAppend )
      Set( _SET_ERRORLOG, iif( HB_ISSTRING( cErrorLog ), cErrorLog, aOld[ 1 ] ), ;
         iif( HB_ISLOGICAL( lErrorLogAppend ), lErrorLogAppend, aOld[ 2 ] ) )
   ENDIF

   RETURN aOld

FUNCTION __ErrorBlock()
   RETURN {| oError | __MinimalErrorHandler( oError ) }

// Writes the error to the standard output and ends the program.
PROCEDURE __MinimalErrorHandler( oError )

   OutStd( "Error" + iif( HB_ISNUMERIC( oError:SubCode ), ": " + hb_ntos( oError:SubCode ), "" ) + "!" + hb_eol() )
   IF HB_ISSTRING( oError:Operation )
      OutStd( "Operation: " + oError:Operation + hb_eol() )
   ENDIF
   IF HB_ISSTRING( oError:Description )
      OutStd( "Description: " + oError:Description + hb_eol() )
   ENDIF
   OutStd( "Procedure: " + ProcName( 2 ) + hb_eol() + "Line: " + hb_ntos( ProcLine( 2 ) ) + hb_eol() )
   ErrorLevel( 1 )
   QUIT

   RETURN

// --- Editors under the names of the library --------------------------------

CLASS XHBEditor FROM HBEditor
ENDCLASS

CLASS xhb_TMemoEditor FROM TMemoEditor
ENDCLASS

// ----- hashes under their older name ---------------------------------------

// The associative array of older xHarbour programs: a hash that keeps the
// order in which keys were added. Its former arguments are an error there.
FUNCTION TAssociativeArray( ... )

   LOCAL hHash

   IF PCount() > 0
      RETURN Throw( ErrorNew( "TObject", 0, 1001, ProcName(), ;
         "No longer supported, please use Hash().", hb_AParams() ) )
   ENDIF
   hHash := Hash()
   HSetAACompatibility( hHash, .T. )

   RETURN hHash

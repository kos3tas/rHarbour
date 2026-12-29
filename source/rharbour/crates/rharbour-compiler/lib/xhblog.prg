// The log of xHarbour (hblog.ch): a logger that gives messages to its
// channels - console, file, table, system log, debugger, e-mail and a
// port of the network.
/*
 * SPDX-License-Identifier: GPL-2.0-or-later
 *
 * Parts of this file come from xHarbour (source/rtl/hblog.prg) and were
 * changed for rHarbour in 2026:
 *
 * Copyright 2003 Giancarlo Niccolai [gian@niccolai.ws]
 *
 * They keep the license of xHarbour: the GNU GPL version 2 or any later
 * version, with the special exception of the Harbour Project. See the
 * files LICENSE, LICENSE-EXCEPTION and NOTICE.md.
 */

#include "common.ch"
#include "fileio.ch"
#include "hbclass.ch"
#include "hblog.ch"

STATIC s_oLogger

// ----- the standard log of the program -------------------------------------

PROCEDURE hb_InitStandardLog( ... )

   LOCAL oChannel

   s_oLogger := hb_Logger():New()
   FOR EACH oChannel IN hb_AParams()
      s_oLogger:AddChannel( oChannel )
   NEXT
   s_oLogger:SetStyle( HB_LOG_ST_DATE + HB_LOG_ST_ISODATE + HB_LOG_ST_TIME + HB_LOG_ST_LEVEL )

   RETURN

PROCEDURE hb_OpenStandardLog()

   s_oLogger:Open()

   RETURN

PROCEDURE hb_StandardLogAdd( oChannel )

   IF s_oLogger != NIL
      s_oLogger:AddChannel( oChannel )
   ENDIF

   RETURN

PROCEDURE hb_CloseStandardLog()

   IF s_oLogger != NIL
      s_oLogger:Close()
   ENDIF

   RETURN

PROCEDURE hb_SetStandardLogStyle( nStyle )

   IF s_oLogger != NIL
      s_oLogger:SetStyle( nStyle )
   ENDIF

   RETURN

PROCEDURE hb_StandardLogName( cName )

   s_oLogger:cProgName := cName

   RETURN

PROCEDURE hb_StandardLog( cMessage, nPriority )

   IF s_oLogger != NIL
      s_oLogger:Log( cMessage, nPriority )
   ENDIF

   RETURN

FUNCTION hb_BldLogMsg( ... )

   LOCAL aParams := hb_AParams()
   LOCAL cMessage := "", xValue

   FOR EACH xValue IN aParams
      cMessage += iif( HB_ISNUMERIC( xValue ), AllTrim( CStr( xValue ) ), CStr( xValue ) )
      IF HB_EnumIndex() < Len( aParams )
         cMessage += " "
      ENDIF
   NEXT

   RETURN cMessage

FUNCTION hb_LogDateStamp()

   RETURN Transform( DToS( Date() ), "@R 9999-99-99" )

// ----- logger --------------------------------------------------------------

CLASS hb_Logger

   DATA cProgName
   DATA aLogToChannel    INIT {}
   DATA nStyle           INIT -1
   DATA nDefaultPriority INIT HB_LOG_INFO

   METHOD New( ... )
   METHOD AddChannel( oChannel ) INLINE AAdd( ::aLogToChannel, oChannel )
   METHOD SetStyle( nStyle ) INLINE ::nStyle := nStyle
   METHOD Open()
   METHOD Close()
   METHOD Log( cMessage, nPriority )

   HIDDEN:
   METHOD NameOfProgram()

ENDCLASS

METHOD New( ... ) CLASS hb_Logger

   LOCAL oChannel

   FOR EACH oChannel IN hb_AParams()
      ::AddChannel( oChannel )
   NEXT

   RETURN Self

METHOD NameOfProgram() CLASS hb_Logger

   LOCAL cName

   IF ::cProgName == NIL
      hb_FNameSplit( hb_argv( 0 ), NIL, @cName )
      ::cProgName := cName
   ENDIF

   RETURN ::cProgName

METHOD Open() CLASS hb_Logger

   LOCAL oChannel

   FOR EACH oChannel IN ::aLogToChannel
      oChannel:Open( ::NameOfProgram() )
   NEXT

   RETURN NIL

METHOD Close() CLASS hb_Logger

   LOCAL oChannel

   FOR EACH oChannel IN ::aLogToChannel
      oChannel:Close( ::NameOfProgram() )
   NEXT

   RETURN NIL

METHOD Log( cMessage, nPriority ) CLASS hb_Logger

   LOCAL oChannel

   DEFAULT nPriority TO ::nDefaultPriority
   FOR EACH oChannel IN ::aLogToChannel
      oChannel:Log( ::nStyle, cMessage, ::cProgName, nPriority )
   NEXT

   RETURN NIL

// ----- what the channels have in common ------------------------------------

CLASS hb_LogChannel

   DATA lOpened INIT .F.

   METHOD New( nLevel ) CONSTRUCTOR
   METHOD Open( cName ) VIRTUAL
   METHOD Close( cName ) VIRTUAL
   METHOD Log( nStyle, cMessage, cName, nPriority )
   METHOD SetActive( lActive ) INLINE ::lActive := lActive
   METHOD Format( nStyle, cMessage, cName, nPriority )

   PROTECTED:
   METHOD Send( nStyle, cMessage, cName, nPriority ) VIRTUAL

   HIDDEN:
   DATA nLevel
   DATA lActive INIT .T.

ENDCLASS

METHOD New( nLevel ) CLASS hb_LogChannel

   ::nLevel := iif( nLevel == NIL, HB_LOG_ALL, nLevel )

   RETURN Self

METHOD Log( nStyle, cMessage, cName, nPriority ) CLASS hb_LogChannel

   IF nPriority <= ::nLevel .AND. ::lActive
      ::Send( nStyle, cMessage, cName, nPriority )
   ENDIF

   RETURN NIL

METHOD Format( nStyle, cMessage, cName, nPriority ) CLASS hb_LogChannel

   LOCAL aLevels := { "CRITICAL", "ERROR", "WARNING", "INFO", "DEBUG" }
   LOCAL cPrefix := ""

   IF hb_bitAnd( nStyle, HB_LOG_ST_DATE ) > 0
      cPrefix += iif( hb_bitAnd( nStyle, HB_LOG_ST_ISODATE ) > 0, hb_LogDateStamp(), DToC( Date() ) ) + " "
   ENDIF
   IF hb_bitAnd( nStyle, HB_LOG_ST_NAME ) > 0
      cPrefix += cName + " "
   ENDIF
   IF hb_bitAnd( nStyle, HB_LOG_ST_TIME ) > 0
      cPrefix += Time() + " "
   ENDIF
   IF hb_bitAnd( nStyle, HB_LOG_ST_LEVEL ) > 0
      IF nPriority >= 1 .AND. nPriority <= Len( aLevels )
         cPrefix += aLevels[ nPriority ] + ": "
      ELSE
         cPrefix += "DEBUG" + hb_NToS( nPriority - HB_LOG_DEBUG ) + ": "
      ENDIF
   ENDIF

   RETURN cPrefix + cMessage

// ----- console -------------------------------------------------------------

CLASS hb_LogConsole FROM hb_LogChannel

   METHOD Open( cName )
   METHOD Close( cName )
   METHOD Out( ... )
   METHOD LogOnVt( lReal ) INLINE ::lRealConsole := lReal

   PROTECTED:
   DATA lRealConsole INIT .T.
   METHOD Send( nStyle, cMessage, cName, nPriority )

ENDCLASS

METHOD Open( cName ) CLASS hb_LogConsole

   IF ::lOpened
      RETURN .F.
   ENDIF
   ::Out( hb_LogDateStamp(), Time(), "--", cName, "start --" )
   ::lOpened := .T.

   RETURN .T.

METHOD Close( cName ) CLASS hb_LogConsole

   IF ! ::lOpened
      RETURN .F.
   ENDIF
   ::Out( hb_LogDateStamp(), Time(), "--", cName, "end --" )
   ::lOpened := .F.

   RETURN .T.

METHOD Send( nStyle, cMessage, cName, nPriority ) CLASS hb_LogConsole

   ::Out( ::Format( nStyle, cMessage, cName, nPriority ) )

   RETURN NIL

METHOD Out( ... ) CLASS hb_LogConsole

   LOCAL cLine := "", xPart

   FOR EACH xPart IN hb_AParams()
      cLine += iif( HB_EnumIndex() > 1, " ", "" ) + CStr( xPart )
   NEXT
   IF ::lRealConsole
      OutStd( cLine, hb_eol() )
   ELSE
      QOut( cLine )
   ENDIF

   RETURN NIL

// ----- file ----------------------------------------------------------------

CLASS hb_LogFile FROM hb_LogChannel

   DATA cFileName
   DATA nFileHandle
   DATA nFileLimit INIT -1
   DATA nBackup    INIT 5

   METHOD New( nLevel, cFileName, nMaxSize, nBackup ) CONSTRUCTOR
   METHOD Open( cName )
   METHOD Close( cName )

   PROTECTED:
   METHOD Send( nStyle, cMessage, cName, nPriority )

   HIDDEN:
   METHOD OpenShared()
   METHOD Rotate()

ENDCLASS

// nMaxSize is in KB; nBackup files name.000, name.001... stay behind.
METHOD New( nLevel, cFileName, nMaxSize, nBackup ) CLASS hb_LogFile

   ::Super:New( nLevel )
   ::cFileName := cFileName
   IF nMaxSize != NIL
      ::nFileLimit := nMaxSize
   ENDIF
   IF nBackup != NIL
      ::nBackup := nBackup
   ENDIF

   RETURN Self

METHOD OpenShared() CLASS hb_LogFile

   IF ! File( ::cFileName )
      FClose( FCreate( ::cFileName ) )
   ENDIF
   ::nFileHandle := FOpen( ::cFileName, FO_READWRITE )
   IF ::nFileHandle > 0
      FSeek( ::nFileHandle, 0, FS_END )
   ENDIF

   RETURN ::nFileHandle >= 0

METHOD Open( cName ) CLASS hb_LogFile

   IF ::lOpened .OR. ! ::OpenShared()
      RETURN .F.
   ENDIF
   FWrite( ::nFileHandle, hb_BldLogMsg( hb_LogDateStamp(), Time(), "--", cName, "start --", hb_eol() ) )
   hb_FCommit( ::nFileHandle )
   ::lOpened := .T.

   RETURN .T.

METHOD Close( cName ) CLASS hb_LogFile

   IF ! ::lOpened
      RETURN .F.
   ENDIF
   FWrite( ::nFileHandle, hb_BldLogMsg( hb_LogDateStamp(), Time(), "--", cName, "end --", hb_eol() ) )
   FClose( ::nFileHandle )
   ::nFileHandle := -1
   ::lOpened := .F.

   RETURN .T.

METHOD Send( nStyle, cMessage, cName, nPriority ) CLASS hb_LogFile

   LOCAL lDone

   FWrite( ::nFileHandle, ::Format( nStyle, cMessage, cName, nPriority ) + hb_eol() )
   lDone := FError() == 0
   hb_FCommit( ::nFileHandle )
   IF ::nFileLimit > 0 .AND. FSeek( ::nFileHandle, 0, FS_RELATIVE ) > ::nFileLimit * 1024
      ::Rotate()
   ENDIF

   RETURN lDone

METHOD Rotate() CLASS hb_LogFile

   LOCAL nFile
   LOCAL bName := {| n | ::cFileName + "." + StrZero( n, 3 ) }

   FWrite( ::nFileHandle, hb_BldLogMsg( hb_LogDateStamp(), Time(), ;
      "LogFile: Closing file due to size limit breaking", hb_eol() ) )
   FClose( ::nFileHandle )

   IF ::nBackup > 1
      IF File( Eval( bName, ::nBackup - 1 ) )
         FErase( Eval( bName, ::nBackup - 1 ) )
      ENDIF
      FOR nFile := ::nBackup - 1 TO 1 STEP -1
         IF File( Eval( bName, nFile - 1 ) )
            FRename( Eval( bName, nFile - 1 ), Eval( bName, nFile ) )
         ENDIF
      NEXT
   ELSEIF File( Eval( bName, 0 ) )
      FErase( Eval( bName, 0 ) )
   ENDIF
   FRename( ::cFileName, Eval( bName, 0 ) )

   IF ::OpenShared()
      FWrite( ::nFileHandle, hb_BldLogMsg( hb_LogDateStamp(), Time(), ;
         "LogFile: Reopening file due to size limit breaking", hb_eol() ) )
   ENDIF

   RETURN NIL

// ----- table ---------------------------------------------------------------

CLASS hb_LogDbf FROM hb_LogChannel

   DATA cDBFName   INIT "messages.dbf"
   DATA cIndexName INIT "messages.cdx"
   DATA cDriver    INIT "DBFCDX"
   DATA aStruct

   METHOD New( nLevel, cDBFName, cIndexName, aStruct, cDriver ) CONSTRUCTOR
   METHOD Open( cName )
   METHOD Close( cName )

   PROTECTED:
   METHOD Send( nStyle, cMessage, cName, nPriority )

ENDCLASS

METHOD New( nLevel, cDBFName, cIndexName, aStruct, cDriver ) CLASS hb_LogDbf

   ::Super:New( nLevel )
   ::aStruct := { ;
      { "PRIORITY", "N",   2, 0 }, ;
      { "PROGNAME", "C",  30, 0 }, ;
      { "MESSAGE",  "C", 250, 0 }, ;
      { "DATE",     "D",   8, 0 }, ;
      { "TIME",     "C",   8, 0 } }
   IF cDBFName != NIL
      ::cDBFName := WithExtension( cDBFName, ".dbf" )
   ENDIF
   IF cIndexName != NIL
      ::cIndexName := WithExtension( cIndexName, ".cdx" )
   ENDIF
   IF aStruct != NIL
      ::aStruct := aStruct
   ENDIF
   IF cDriver != NIL
      ::cDriver := cDriver
   ENDIF

   RETURN Self

STATIC FUNCTION WithExtension( cFile, cExtension )

   LOCAL cExt

   hb_FNameSplit( cFile, NIL, NIL, @cExt )

   RETURN iif( Empty( cExt ), cFile + cExtension, cFile )

METHOD Open( cName ) CLASS hb_LogDbf

   LOCAL nOldArea := Select()

   IF ::lOpened
      RETURN .F.
   ENDIF
   IF ! File( ::cDBFName )
      dbCreate( ::cDBFName, ::aStruct )
   ENDIF
   // a key of CDX has at most 240 bytes, so not the whole message
   IF ! File( ::cIndexName )
      dbUseArea( .T., ::cDriver, ::cDBFName, "LogDbf", .T. )
      INDEX ON DToS( FIELD->date ) + FIELD->time + Str( FIELD->priority, 2 ) + Left( FIELD->message, 200 ) ;
         TAG "datetime" TO ( ::cIndexName )
      INDEX ON Str( FIELD->priority, 2 ) + DToS( FIELD->date ) + FIELD->time + Left( FIELD->message, 200 ) ;
         TAG "priority" TO ( ::cIndexName )
      LogDbf->( dbCloseArea() )
   ENDIF
   dbUseArea( .T., ::cDriver, ::cDBFName, "LogDbf", .T. )
   SET INDEX TO ( ::cIndexName )
   dbSelectArea( nOldArea )

   ::lOpened := .T.
   ::Send( NIL, "-- start --", cName, HB_LOG_INFO )

   RETURN .T.

METHOD Close( cName ) CLASS hb_LogDbf

   IF ! ::lOpened
      RETURN .F.
   ENDIF
   ::Send( NIL, "-- end --", cName, HB_LOG_INFO )
   LogDbf->( dbCloseArea() )
   ::lOpened := .F.

   RETURN .T.

METHOD Send( nStyle, cMessage, cName, nPriority ) CLASS hb_LogDbf

   HB_SYMBOL_UNUSED( nStyle )
   LogDbf->( dbAppend() )
   LogDbf->priority := nPriority
   LogDbf->date := Date()
   LogDbf->time := Time()
   LogDbf->progname := cName
   LogDbf->message := cMessage
   LogDbf->( dbCommit() )
   LogDbf->( dbUnlock() )

   RETURN .T.

// ----- log of the system ---------------------------------------------------

CLASS hb_LogSyslog FROM hb_LogChannel

   DATA nId

   METHOD New( nLevel, nId ) CONSTRUCTOR
   METHOD Open( cName )
   METHOD Close( cName )

   PROTECTED:
   METHOD Send( nStyle, cMessage, cName, nPriority )

ENDCLASS

METHOD New( nLevel, nId ) CLASS hb_LogSyslog

   ::Super:New( nLevel )
   ::nId := nId

   RETURN Self

METHOD Open( cName ) CLASS hb_LogSyslog

   IF ::lOpened
      RETURN .F.
   ENDIF

   RETURN ::lOpened := hb_SyslogOpen( cName )

METHOD Close( cName ) CLASS hb_LogSyslog

   IF ! ::lOpened .OR. ! hb_SyslogClose( cName )
      RETURN .F.
   ENDIF
   ::lOpened := .F.

   RETURN .T.

METHOD Send( nStyle, cMessage, cName, nPriority ) CLASS hb_LogSyslog

   HB_SYMBOL_UNUSED( nStyle )

   RETURN hb_SyslogMessage( ::Format( HB_LOG_ST_LEVEL, cMessage, cName, nPriority ), nPriority, ::nId )

// ----- debugger ------------------------------------------------------------

CLASS hb_LogDebug FROM hb_LogChannel

   DATA nMaxLevel

   METHOD New( nLevel, nMaxLevel ) CONSTRUCTOR
   METHOD Open() INLINE .T.
   METHOD Close() INLINE .T.

   PROTECTED:
   METHOD Send( nStyle, cMessage, cName, nPriority )

ENDCLASS

METHOD New( nLevel, nMaxLevel ) CLASS hb_LogDebug

   ::Super:New( nLevel )
   ::nMaxLevel := nMaxLevel

   RETURN Self

METHOD Send( nStyle, cMessage, cName, nPriority ) CLASS hb_LogDebug

   IF Empty( ::nMaxLevel ) .OR. nPriority >= ::nMaxLevel
      hb_OutDebug( ::Format( nStyle, cMessage, cName, nPriority ) )
   ENDIF

   RETURN NIL

// ----- e-mail --------------------------------------------------------------

CLASS hb_LogEmail FROM hb_LogChannel

   DATA cServer
   DATA cAddress INIT "log@localhost"
   DATA cSubject INIT "Log message from application"
   DATA cSendTo
   DATA cHelo    INIT "localhost"
   DATA nPort    INIT 25
   DATA cPrefix
   DATA cPostfix

   METHOD New( nLevel, cHelo, cServer, cSendTo, cSubject, cFrom ) CONSTRUCTOR
   METHOD Open()
   METHOD Close()

   PROTECTED:
   METHOD Send( nStyle, cMessage, cName, nPriority )

   HIDDEN:
   METHOD Prepare( nStyle, cMessage, cName, nPriority )

ENDCLASS

METHOD New( nLevel, cHelo, cServer, cSendTo, cSubject, cFrom ) CLASS hb_LogEmail

   LOCAL nAt

   ::Super:New( nLevel )
   IF ( nAt := At( ":", cServer ) ) > 0
      ::nPort := Val( SubStr( cServer, nAt + 1 ) )
      cServer := Left( cServer, nAt - 1 )
   ENDIF
   ::cServer := cServer
   ::cSendTo := cSendTo
   IF cHelo != NIL
      ::cHelo := cHelo
   ENDIF
   IF cSubject != NIL
      ::cSubject := cSubject
   ENDIF
   IF cFrom != NIL
      ::cAddress := cFrom
   ENDIF

   RETURN Self

METHOD Open() CLASS hb_LogEmail

   hb_inetInit()

   RETURN .T.

METHOD Close() CLASS hb_LogEmail

   hb_inetCleanup()

   RETURN .T.

// Every message is a mail of its own; .F. when the server refuses a step.
METHOD Send( nStyle, cMessage, cName, nPriority ) CLASS hb_LogEmail

   LOCAL hSocket := hb_inetCreate( 10000 )
   LOCAL cText := ::Prepare( nStyle, cMessage, cName, nPriority )
   LOCAL cStep, lDone := .F.

   hb_inetConnect( ::cServer, ::nPort, hSocket )
   IF hb_inetErrorCode( hSocket ) == 0 .AND. ServerAgrees( hSocket )
      lDone := .T.
      FOR EACH cStep IN { ;
            "HELO " + ::cHelo, ;
            "MAIL FROM: <" + ::cAddress + ">", ;
            "RCPT TO: <" + ::cSendTo + ">", ;
            "DATA", ;
            cText + hb_inetCRLF() + ".", ;
            "QUIT" }
         hb_inetSendAll( hSocket, cStep + hb_inetCRLF() )
         IF ! ServerAgrees( hSocket )
            lDone := .F.
            EXIT
         ENDIF
      NEXT
   ENDIF
   hb_inetClose( hSocket )

   RETURN lDone

STATIC FUNCTION ServerAgrees( hSocket )

   LOCAL nLength
   LOCAL cReply := hb_inetRecvLine( hSocket, @nLength, 512 )

   RETURN hb_inetErrorCode( hSocket ) == 0 .AND. HB_ISSTRING( cReply ) .AND. ! Left( cReply, 1 ) $ "45"

METHOD Prepare( nStyle, cMessage, cName, nPriority ) CLASS hb_LogEmail

   LOCAL cEol := hb_inetCRLF()
   LOCAL cText := ::Format( nStyle, cMessage, cName, nPriority )

   IF ! Empty( ::cPrefix )
      cText := ::cPrefix + cEol + cEol + cText
   ENDIF
   IF ! Empty( ::cPostfix )
      cText += cEol + cEol + ::cPostfix + cEol
   ENDIF
   // A line with a dot alone would end the mail.
   cText := StrTran( cText, cEol + ".", cEol + ".." )
   IF Left( cText, 1 ) == "."
      cText := "." + cText
   ENDIF

   RETURN "From: " + ::cAddress + cEol + "To: " + ::cSendTo + cEol + ;
      "Subject: " + ::cSubject + cEol + cEol + cText

// ----- network port --------------------------------------------------------

CLASS hb_LogInetPort FROM hb_LogChannel

   DATA nPort      INIT 7761
   DATA aListeners INIT {}
   DATA skIn

   METHOD New( nLevel, nPort ) CONSTRUCTOR
   METHOD Open( cName )
   METHOD Close( cName )
   METHOD Connections()
   METHOD BroadcastMessage( cMessage )
   METHOD AcceptCon()

   PROTECTED:
   DATA nIdle
   METHOD Send( nStyle, cMessage, cName, nPriority )

ENDCLASS

METHOD New( nLevel, nPort ) CLASS hb_LogInetPort

   ::Super:New( nLevel )
   IF nPort != NIL
      ::nPort := nPort
   ENDIF

   RETURN Self

// Without threads new listeners are taken while the program waits for a
// key and before every message.
METHOD Open() CLASS hb_LogInetPort

   LOCAL Self2 := Self

   hb_inetInit()
   ::skIn := hb_inetServer( ::nPort )
   IF ::skIn == NIL .OR. hb_inetErrorCode( ::skIn ) != 0
      ::skIn := NIL
      RETURN .F.
   ENDIF
   hb_inetTimeout( ::skIn, 0 )
   ::nIdle := hb_IdleAdd( {|| Self2:AcceptCon() } )

   RETURN .T.

METHOD Close() CLASS hb_LogInetPort

   LOCAL hSocket

   IF ::skIn == NIL
      RETURN .F.
   ENDIF
   hb_IdleDel( ::nIdle )
   hb_inetClose( ::skIn )
   ::skIn := NIL
   FOR EACH hSocket IN ::aListeners
      hb_inetClose( hSocket )
   NEXT
   ::aListeners := {}
   hb_inetCleanup()

   RETURN .T.

METHOD AcceptCon() CLASS hb_LogInetPort

   LOCAL hSocket

   DO WHILE ::skIn != NIL .AND. hb_inetDataReady( ::skIn, 0 ) > 0
      hSocket := hb_inetAccept( ::skIn )
      IF hSocket == NIL
         EXIT
      ENDIF
      AAdd( ::aListeners, hSocket )
   ENDDO

   RETURN .T.

METHOD Send( nStyle, cMessage, cName, nPriority ) CLASS hb_LogInetPort

   RETURN ::BroadcastMessage( ::Format( nStyle, cMessage, cName, nPriority ) + hb_inetCRLF() )

METHOD BroadcastMessage( cMessage ) CLASS hb_LogInetPort

   LOCAL nAt := 1

   DEFAULT cMessage TO ""
   ::AcceptCon()
   DO WHILE nAt <= Len( ::aListeners )
      hb_inetSendAll( ::aListeners[ nAt ], cMessage )
      IF hb_inetErrorCode( ::aListeners[ nAt ] ) != 0
         hb_inetClose( ::aListeners[ nAt ] )
         ADel( ::aListeners, nAt, .T. )
      ELSE
         nAt++
      ENDIF
   ENDDO

   RETURN .T.

// The listeners still there: a zero byte tells who has left.
METHOD Connections() CLASS hb_LogInetPort

   ::BroadcastMessage( Chr( 0 ) )

   RETURN Len( ::aListeners )

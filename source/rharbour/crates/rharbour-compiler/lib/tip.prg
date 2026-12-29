/*
 * TIP (Internet protocols) of the rHarbour library: TUrl, the client
 * base class TIPClient, the encoders, the mail message TIPMail and the
 * tip_*() functions. The protocol clients are in tipcli.prg.
 *
 * Written for rHarbour; the class, method and function names and their
 * parameters follow the hbtip library of Harbour 3.2 (contrib/hbtip), so
 * that programs written for it work. TLS
 * (https, smtps, pop3s, STARTTLS) uses hb_inetTLSConnect().
 */
/*
 * SPDX-License-Identifier: GPL-2.0-or-later
 *
 * Parts of this file come from Harbour (contrib/hbtip/url.prg, client.prg,
 * encoder.prg, encb64.prg, encqp.prg, encurl.prg, mail.prg, mailassy.prg,
 * mailsend.prg) and were changed for rHarbour in 2026:
 *
 * Copyright 2003 Giancarlo Niccolai <gian@niccolai.ws>
 * Copyright 2007 Hannes Ziegler <hz AT knowlexbase.com>
 * Copyright 2007 Toninho@fwi
 * Copyright 2007 Luiz Rafael Culik Guimaraes and Patrick Mast
 * Copyright 2009 Luiz Rafael Culik (luiz at xharbour dot com dot br)
 * Copyright 2009-2017 Viktor Szakats (vszakats.net/harbour)
 * Copyright 2015 Jean Lefebvre
 *
 * They keep the license of Harbour: the GNU GPL version 2 or any later
 * version, with the special exception of the Harbour Project. See the
 * files LICENSE, LICENSE-EXCEPTION and NOTICE.md.
 */

#include "hbclass.ch"
#include "common.ch"
#include "fileio.ch"

#define CRLF  Chr( 13 ) + Chr( 10 )

/* ---------------------------------------------------------------------
 * TUrl: proto://user:password@server:port/path/file?query
 * ------------------------------------------------------------------ */

CREATE CLASS TUrl

   EXPORTED:

   VAR cAddress   INIT ""
   VAR cProto     INIT ""
   VAR cServer    INIT ""
   VAR cPath      INIT ""
   VAR cQuery     INIT ""
   VAR cFile      INIT ""
   VAR nPort      INIT -1
   VAR cUserid    INIT ""
   VAR cPassword  INIT ""

   METHOD New( cUrl )
   METHOD SetAddress( cUrl )
   METHOD BuildAddress()
   METHOD BuildQuery()
   METHOD AddGetForm( xPostData )

ENDCLASS

METHOD New( cUrl ) CLASS TUrl

   ::SetAddress( cUrl )

   RETURN Self

/* Splits the address into its parts; .F. when it has no server and no
   path. */
METHOD SetAddress( cUrl ) CLASS TUrl

   LOCAL nPos, cAuth, cRest, cHostPort

   ::cAddress := ""
   ::cProto := ""
   ::cServer := ""
   ::cPath := ""
   ::cQuery := ""
   ::cFile := ""
   ::nPort := -1
   ::cUserid := ""
   ::cPassword := ""

   IF ! HB_ISSTRING( cUrl ) .OR. Empty( cUrl )
      RETURN .T.
   ENDIF

   ::cAddress := cUrl
   cRest := AllTrim( cUrl )

   IF ( nPos := At( "://", cRest ) ) > 0
      ::cProto := Lower( Left( cRest, nPos - 1 ) )
      cRest := SubStr( cRest, nPos + 3 )
   ENDIF

   /* the query */
   IF ( nPos := At( "?", cRest ) ) > 0
      ::cQuery := SubStr( cRest, nPos + 1 )
      cRest := Left( cRest, nPos - 1 )
   ENDIF

   /* the authority (user, password, server, port) up to the first "/" */
   IF ( nPos := At( "/", cRest ) ) > 0
      cAuth := Left( cRest, nPos - 1 )
      cRest := SubStr( cRest, nPos )
   ELSE
      cAuth := cRest
      cRest := ""
   ENDIF

   IF ( nPos := RAt( "@", cAuth ) ) > 0
      cHostPort := SubStr( cAuth, nPos + 1 )
      cAuth := Left( cAuth, nPos - 1 )
      IF ( nPos := At( ":", cAuth ) ) > 0
         ::cUserid := Left( cAuth, nPos - 1 )
         ::cPassword := SubStr( cAuth, nPos + 1 )
      ELSE
         ::cUserid := cAuth
      ENDIF
   ELSE
      cHostPort := cAuth
   ENDIF

   /* the port; an IPv6 address stays in brackets */
   IF ( nPos := RAt( ":", cHostPort ) ) > 0 .AND. nPos > RAt( "]", cHostPort )
      ::nPort := Val( SubStr( cHostPort, nPos + 1 ) )
      IF ::nPort <= 0
         ::nPort := -1
      ENDIF
      cHostPort := Left( cHostPort, nPos - 1 )
   ENDIF
   ::cServer := cHostPort

   /* path and file */
   IF ! Empty( cRest )
      nPos := RAt( "/", cRest )
      ::cPath := Left( cRest, nPos )
      ::cFile := SubStr( cRest, nPos + 1 )
   ENDIF

   RETURN ! ( Empty( ::cServer ) .AND. Empty( ::cPath ) )

METHOD BuildAddress() CLASS TUrl

   LOCAL cRet := ""

   IF ! Empty( ::cProto )
      cRet += Lower( ::cProto ) + "://"
   ENDIF
   IF ! Empty( ::cUserid )
      cRet += ::cUserid
      IF ! Empty( ::cPassword )
         cRet += ":" + ::cPassword
      ENDIF
      cRet += "@"
   ENDIF
   cRet += ::cServer
   IF ::nPort > 0
      cRet += ":" + hb_ntos( ::nPort )
   ENDIF
   IF Empty( ::cPath ) .AND. ( ! Empty( ::cFile ) .OR. ! Empty( ::cQuery ) )
      cRet += "/"
   ELSE
      cRet += ::cPath
   ENDIF
   cRet += ::cFile
   IF ! Empty( ::cQuery )
      cRet += "?" + ::cQuery
   ENDIF
   ::cAddress := cRet

   RETURN cRet

/* The part of a request line: path, file and query. */
METHOD BuildQuery() CLASS TUrl

   LOCAL cRet := iif( Empty( ::cPath ), "/", ::cPath ) + ::cFile

   IF ! Empty( ::cQuery )
      cRet += "?" + ::cQuery
   ENDIF

   RETURN cRet

/* Adds form fields to the query: a hash, an array of { name, value }
   pairs or a ready string. */
METHOD AddGetForm( xPostData ) CLASS TUrl

   LOCAL cData := __tip_FormData( xPostData )

   IF ! Empty( cData )
      ::cQuery += iif( Empty( ::cQuery ), "", "&" ) + cData
   ENDIF

   RETURN ::cQuery

FUNCTION __tip_FormData( xPostData )

   LOCAL cData := "", xItem, nPos

   DO CASE
   CASE HB_ISHASH( xPostData )
      FOR nPos := 1 TO Len( xPostData )
         cData += iif( nPos > 1, "&", "" ) + ;
            tip_URLEncode( __tip_AsText( hb_HKeyAt( xPostData, nPos ) ) ) + "=" + ;
            tip_URLEncode( __tip_AsText( hb_HValueAt( xPostData, nPos ) ) )
      NEXT
   CASE HB_ISARRAY( xPostData )
      FOR EACH xItem IN xPostData
         IF HB_ISARRAY( xItem ) .AND. Len( xItem ) >= 2
            cData += iif( Empty( cData ), "", "&" ) + ;
               tip_URLEncode( __tip_AsText( xItem[ 1 ] ) ) + "=" + ;
               tip_URLEncode( __tip_AsText( xItem[ 2 ] ) )
         ENDIF
      NEXT
   CASE HB_ISSTRING( xPostData )
      cData := xPostData
   ENDCASE

   RETURN cData

FUNCTION __tip_AsText( xValue )

   SWITCH ValType( xValue )
   CASE "C"
   CASE "M"
      RETURN xValue
   CASE "N"
      RETURN hb_ntos( xValue )
   CASE "D"
      RETURN DToS( xValue )
   CASE "L"
      RETURN iif( xValue, "1", "0" )
   ENDSWITCH

   RETURN ""

/* ---------------------------------------------------------------------
 * TIPClient: the connection, the trace log and reading/writing
 * ------------------------------------------------------------------ */

CREATE CLASS TIPClient

   EXPORTED:

   VAR oUrl
   VAR oCredentials
   VAR nStatus             INIT 0
   VAR cReply              INIT ""
   VAR nAccessMode         INIT 0
   VAR nWrite              INIT 0
   VAR nRead               INIT 0
   VAR nLastRead           INIT 0
   VAR nLastWrite          INIT 0
   VAR nLength             INIT -1
   VAR bEof                INIT .F.
   VAR isOpen              INIT .F.
   VAR bInitialized        INIT .F.
   VAR exGauge
   VAR Cargo
   VAR nConnTimeout        INIT 5000
   VAR nDefaultRcvBuffSize INIT 65536
   VAR nDefaultSndBuffSize INIT 65536
   VAR nDefaultPort        INIT -1
   VAR SocketCon
   VAR lTrace              INIT .F.
   VAR nHandle             INIT -1
   VAR bTrace
   VAR lSSL                INIT .F.
   VAR lHasSSL             INIT .T.
   VAR cCRLF               INIT CRLF

   METHOD New( oUrl, xTrace, oCredentials )
   METHOD Open( cUrl )
   METHOD EnableSSL( lEnable )
   METHOD ActivateSSL()
   METHOD Read( nLen )
   METHOD ReadToFile( cFile, nMode, nSize )
   METHOD Write( cData, nLen, lCommit )
   METHOD WriteFromFile( cFile )
   METHOD Commit()
   METHOD Reset()
   METHOD Close()
   METHOD HasSSL() INLINE ::lHasSSL
   METHOD InetSendAll( SocketCon, cData, nLen )
   METHOD InetRecv( SocketCon, cBuffer, nLen )
   METHOD InetRecvLine( SocketCon, nRet, nSize )
   METHOD InetRecvAll( SocketCon, cBuffer, nSize )
   METHOD InetCount( SocketCon ) INLINE hb_inetCount( SocketCon )
   METHOD InetErrorCode( SocketCon )
   METHOD InetErrorDesc( SocketCon )
   METHOD InetConnect( cServer, nPort, SocketCon )
   METHOD InetTimeOut( SocketCon, nConnTimeout )
   METHOD Log( ... )
   METHOD SendLine( cLine )
   METHOD RecvLine()

ENDCLASS

METHOD New( oUrl, xTrace, oCredentials ) CLASS TIPClient

   LOCAL nNum, cName

   IF HB_ISSTRING( oUrl )
      oUrl := TUrl():New( oUrl )
   ENDIF
   ::oUrl := oUrl
   ::oCredentials := oCredentials

   IF HB_ISOBJECT( oUrl )
      SWITCH Lower( oUrl:cProto )
      CASE "https"
      CASE "smtps"
      CASE "pop3s"
      CASE "pops"
      CASE "ftps"
         ::EnableSSL( .T. )
         EXIT
      ENDSWITCH
   ENDIF

   DO CASE
   CASE HB_ISLOGICAL( xTrace ) .AND. xTrace
      cName := iif( HB_ISOBJECT( oUrl ) .AND. ! Empty( oUrl:cProto ), Lower( oUrl:cProto ), "tip" )
      nNum := 1
      DO WHILE hb_FileExists( cName + "-" + hb_ntos( nNum ) + ".log" )
         nNum++
      ENDDO
      ::nHandle := FCreate( cName + "-" + hb_ntos( nNum ) + ".log" )
      ::lTrace := ::nHandle != F_ERROR
   CASE HB_ISSTRING( xTrace ) .AND. ! Empty( xTrace )
      ::nHandle := FCreate( xTrace )
      ::lTrace := ::nHandle != F_ERROR
   CASE HB_ISEVALITEM( xTrace )
      ::bTrace := xTrace
      ::lTrace := .T.
   ENDCASE

   RETURN Self

METHOD Open( cUrl ) CLASS TIPClient

   LOCAL nPort

   IF HB_ISSTRING( cUrl ) .AND. ! Empty( cUrl )
      ::oUrl := TUrl():New( cUrl )
   ENDIF
   IF ! HB_ISOBJECT( ::oUrl ) .OR. Empty( ::oUrl:cServer )
      RETURN .F.
   ENDIF

   nPort := iif( ::oUrl:nPort > 0, ::oUrl:nPort, ::nDefaultPort )

   ::SocketCon := hb_inetCreate()
   ::InetTimeOut( ::SocketCon, ::nConnTimeout )
   ::InetConnect( ::oUrl:cServer, nPort, ::SocketCon )
   IF ::InetErrorCode( ::SocketCon ) != 0
      ::Log( "connect", ::oUrl:cServer, nPort, ::InetErrorDesc( ::SocketCon ) )
      RETURN .F.
   ENDIF
   ::Log( "connect", ::oUrl:cServer, nPort )

   IF ::lSSL .AND. ! ::ActivateSSL()
      RETURN .F.
   ENDIF

   ::isOpen := .T.
   ::nRead := 0
   ::nWrite := 0
   ::nLastRead := 0
   ::nLastWrite := 0
   ::bEof := .F.
   ::bInitialized := .F.
   ::cReply := ""

   RETURN .T.

METHOD EnableSSL( lEnable ) CLASS TIPClient

   LOCAL lOld := ::lSSL

   IF HB_ISLOGICAL( lEnable )
      ::lSSL := lEnable
   ENDIF

   RETURN lOld

/* Starts TLS on the connected socket (SSL at connect and STARTTLS). */
METHOD ActivateSSL() CLASS TIPClient

   LOCAL lOk := hb_inetTLSConnect( ::SocketCon, ::oUrl:cServer )

   ::Log( "tls", iif( lOk, "ok", ::InetErrorDesc( ::SocketCon ) ) )
   IF lOk
      ::lSSL := .T.
   ENDIF

   RETURN lOk

/* Reads nLen bytes, or everything up to the end of the data without
   nLen; NIL on an error. */
METHOD Read( nLen ) CLASS TIPClient

   LOCAL cRet := "", cBuffer, nGot

   IF ::bEof
      RETURN NIL
   ENDIF
   IF ::nLength >= 0
      nLen := iif( HB_ISNUMERIC( nLen ), Min( nLen, ::nLength - ::nRead ), ::nLength - ::nRead )
   ENDIF

   DO WHILE ! HB_ISNUMERIC( nLen ) .OR. Len( cRet ) < nLen
      cBuffer := Space( iif( HB_ISNUMERIC( nLen ), Min( nLen - Len( cRet ), ::nDefaultRcvBuffSize ), ::nDefaultRcvBuffSize ) )
      IF Len( cBuffer ) == 0
         EXIT
      ENDIF
      nGot := ::InetRecv( ::SocketCon, @cBuffer, Len( cBuffer ) )
      IF nGot <= 0
         IF nGot < 0 .AND. Empty( cRet )
            RETURN NIL
         ENDIF
         ::bEof := .T.
         EXIT
      ENDIF
      cRet += Left( cBuffer, nGot )
      ::nRead += nGot
      IF HB_ISEVALITEM( ::exGauge )
         Eval( ::exGauge, ::nRead, ::nLength, Self )
      ENDIF
   ENDDO
   ::nLastRead := Len( cRet )
   IF ::nLength >= 0 .AND. ::nRead >= ::nLength
      ::bEof := .T.
   ENDIF

   RETURN cRet

METHOD ReadToFile( cFile, nMode, nSize ) CLASS TIPClient

   LOCAL nFile, cData

   HB_SYMBOL_UNUSED( nMode )
   HB_SYMBOL_UNUSED( nSize )

   IF ( nFile := FCreate( cFile ) ) == F_ERROR
      RETURN .F.
   ENDIF
   DO WHILE ( cData := ::Read( ::nDefaultRcvBuffSize ) ) != NIL .AND. ! Empty( cData )
      FWrite( nFile, cData )
   ENDDO
   FClose( nFile )

   RETURN cData != NIL .OR. ::bEof

METHOD Write( cData, nLen, lCommit ) CLASS TIPClient

   IF ! HB_ISNUMERIC( nLen ) .OR. nLen <= 0
      nLen := Len( cData )
   ENDIF
   ::nLastWrite := ::InetSendAll( ::SocketCon, cData, nLen )
   IF ::nLastWrite > 0
      ::nWrite += ::nLastWrite
   ENDIF
   IF HB_ISLOGICAL( lCommit ) .AND. lCommit
      ::Commit()
   ENDIF

   RETURN ::nLastWrite

METHOD WriteFromFile( cFile ) CLASS TIPClient

   LOCAL cData := hb_MemoRead( cFile )

   IF ! hb_FileExists( cFile )
      RETURN .F.
   ENDIF

   RETURN Empty( cData ) .OR. ::Write( cData ) == Len( cData )

METHOD Commit() CLASS TIPClient
   RETURN .T.

METHOD Reset() CLASS TIPClient

   ::bInitialized := .F.
   ::bEof := .F.

   RETURN .T.

METHOD Close() CLASS TIPClient

   LOCAL nRet := -1

   IF ::SocketCon != NIL
      nRet := hb_inetClose( ::SocketCon )
   ENDIF
   ::isOpen := .F.
   ::Log( "close" )
   IF ::nHandle != -1
      FClose( ::nHandle )
      ::nHandle := -1
   ENDIF

   RETURN nRet

METHOD InetSendAll( SocketCon, cData, nLen ) CLASS TIPClient

   IF ! HB_ISNUMERIC( nLen )
      nLen := Len( cData )
   ENDIF

   RETURN hb_inetSendAll( SocketCon, cData, nLen )

METHOD InetRecv( SocketCon, cBuffer, nLen ) CLASS TIPClient
   RETURN hb_inetRecv( SocketCon, @cBuffer, nLen )

METHOD InetRecvLine( SocketCon, nRet, nSize ) CLASS TIPClient

   LOCAL cRet := hb_inetRecvLine( SocketCon, @nRet, nSize )

   ::Log( "<<", iif( nRet > 0, cRet, "(" + hb_ntos( nRet ) + ")" ) )

   RETURN iif( nRet > 0, cRet, NIL )

METHOD InetRecvAll( SocketCon, cBuffer, nSize ) CLASS TIPClient
   RETURN hb_inetRecvAll( SocketCon, @cBuffer, nSize )

METHOD InetErrorCode( SocketCon ) CLASS TIPClient
   RETURN iif( SocketCon == NIL, -4, hb_inetErrorCode( SocketCon ) )

METHOD InetErrorDesc( SocketCon ) CLASS TIPClient
   RETURN iif( SocketCon == NIL, "", hb_inetErrorDesc( SocketCon ) )

METHOD InetConnect( cServer, nPort, SocketCon ) CLASS TIPClient

   hb_inetConnect( cServer, nPort, SocketCon )
   IF hb_inetErrorCode( SocketCon ) != 0
      RETURN NIL
   ENDIF
   IF HB_ISNUMERIC( ::nDefaultSndBuffSize ) .AND. ::nDefaultSndBuffSize > 0
      hb_inetSetSndBufSize( SocketCon, ::nDefaultSndBuffSize )
   ENDIF
   IF HB_ISNUMERIC( ::nDefaultRcvBuffSize ) .AND. ::nDefaultRcvBuffSize > 0
      hb_inetSetRcvBufSize( SocketCon, ::nDefaultRcvBuffSize )
   ENDIF

   RETURN NIL

METHOD InetTimeOut( SocketCon, nConnTimeout ) CLASS TIPClient

   IF HB_ISNUMERIC( nConnTimeout )
      ::nConnTimeout := nConnTimeout
   ENDIF
   IF HB_ISNUMERIC( ::nConnTimeout )
      RETURN hb_inetTimeout( SocketCon, ::nConnTimeout )
   ENDIF

   RETURN NIL

/* One line of the trace: to the log file or the trace block. Passwords
   in AUTH and PASS commands are not written. */
METHOD Log( ... ) CLASS TIPClient

   LOCAL cMsg := "", xParam

   IF ! ::lTrace
      RETURN Self
   ENDIF
   FOR EACH xParam IN hb_AParams()
      cMsg += iif( Empty( cMsg ), "", " " ) + iif( HB_ISSTRING( xParam ), xParam, hb_CStr( xParam ) )
   NEXT
   IF ::bTrace != NIL
      Eval( ::bTrace, cMsg )
   ELSEIF ::nHandle != -1
      FWrite( ::nHandle, cMsg + CRLF )
   ENDIF

   RETURN Self

/* Sends one command line (CR LF is added). */
METHOD SendLine( cLine ) CLASS TIPClient

   LOCAL cShown := cLine

   IF hb_LeftEq( Upper( cLine ), "PASS " )
      cShown := "PASS ****"
   ENDIF
   ::Log( ">>", cShown )

   RETURN ::InetSendAll( ::SocketCon, cLine + ::cCRLF ) > 0

/* One reply line, NIL on an error. */
METHOD RecvLine() CLASS TIPClient

   LOCAL nRet := 0

   RETURN ::InetRecvLine( ::SocketCon, @nRet, 65536 )

/* ---------------------------------------------------------------------
 * Encoders: Base64, quoted-printable, URL, 7bit/8bit
 * ------------------------------------------------------------------ */

CREATE CLASS TIPEncoder

   EXPORTED:

   VAR cName INIT "as-is"

   METHOD New( cModel )
   METHOD Encode( cData ) INLINE cData
   METHOD Decode( cData ) INLINE cData

ENDCLASS

METHOD New( cModel ) CLASS TIPEncoder

   IF HB_ISSTRING( cModel )
      ::cName := cModel
   ENDIF

   RETURN Self

CREATE CLASS TIPEncoderBase64 INHERIT TIPEncoder

   EXPORTED:

   VAR bHttpExcept INIT .F.

   METHOD New() INLINE ( ::cName := "base64", Self )
   METHOD Encode( cData ) INLINE hb_base64Encode( cData, iif( ::bHttpExcept, 0, 76 ) )
   METHOD Decode( cData ) INLINE hb_base64Decode( cData )

ENDCLASS

CREATE CLASS TIPEncoderQP INHERIT TIPEncoder

   EXPORTED:

   METHOD New() INLINE ( ::cName := "quoted-printable", Self )
   METHOD Encode( cData ) INLINE tip_QPEncode( cData )
   METHOD Decode( cData ) INLINE tip_QPDecode( cData )

ENDCLASS

CREATE CLASS TIPEncoderUrl INHERIT TIPEncoder

   EXPORTED:

   METHOD New() INLINE ( ::cName := "url", Self )
   METHOD Encode( cData ) INLINE tip_URLEncode( cData )
   METHOD Decode( cData ) INLINE tip_URLDecode( cData )

ENDCLASS

CREATE CLASS TIPEncoder7bit INHERIT TIPEncoder

   EXPORTED:

   METHOD New() INLINE ( ::cName := "7bit", Self )

ENDCLASS

CREATE CLASS TIPEncoder8bit INHERIT TIPEncoder

   EXPORTED:

   METHOD New() INLINE ( ::cName := "8bit", Self )

ENDCLASS

/* The encoder of a transfer encoding name; "as-is" for unknown names. */
FUNCTION tip_GetEncoder( cModel )

   IF ! HB_ISSTRING( cModel )
      cModel := "as-is"
   ENDIF

   SWITCH Lower( cModel )
   CASE "base64"
      RETURN TIPEncoderBase64():New()
   CASE "quoted-printable"
   CASE "qp"
      RETURN TIPEncoderQP():New()
   CASE "url"
   CASE "urlencoded"
      RETURN TIPEncoderUrl():New()
   CASE "7bit"
      RETURN TIPEncoder7bit():New()
   CASE "8bit"
      RETURN TIPEncoder8bit():New()
   ENDSWITCH

   RETURN TIPEncoder():New( Lower( cModel ) )

/* Quoted-printable (RFC 2045): lines of at most 76 characters, CR LF
   kept as line ends. */
FUNCTION tip_QPEncode( cData )

   LOCAL cRet := "", cLine := "", nPos, cChar, nCode, cOut
   LOCAL nLen := Len( cData )

   FOR nPos := 1 TO nLen
      cChar := SubStr( cData, nPos, 1 )
      nCode := Asc( cChar )
      IF cChar == Chr( 13 ) .AND. SubStr( cData, nPos + 1, 1 ) == Chr( 10 )
         /* spaces before the line end must be encoded */
         IF Right( cLine, 1 ) == " " .OR. Right( cLine, 1 ) == Chr( 9 )
            cLine := Left( cLine, Len( cLine ) - 1 ) + "=" + hb_NumToHex( Asc( Right( cLine, 1 ) ), 2 )
         ENDIF
         cRet += cLine + CRLF
         cLine := ""
         nPos++
         LOOP
      ENDIF
      IF ( nCode >= 33 .AND. nCode <= 126 .AND. nCode != 61 ) .OR. nCode == 32 .OR. nCode == 9
         cOut := cChar
      ELSE
         cOut := "=" + hb_NumToHex( nCode, 2 )
      ENDIF
      IF Len( cLine ) + Len( cOut ) > 75
         cRet += cLine + "=" + CRLF
         cLine := ""
      ENDIF
      cLine += cOut
   NEXT
   IF Right( cLine, 1 ) == " " .OR. Right( cLine, 1 ) == Chr( 9 )
      cLine := Left( cLine, Len( cLine ) - 1 ) + "=" + hb_NumToHex( Asc( Right( cLine, 1 ) ), 2 )
   ENDIF

   RETURN cRet + cLine

FUNCTION tip_QPDecode( cData )

   LOCAL cRet := "", nPos := 1, nAt, cHex
   LOCAL nLen := Len( cData )

   DO WHILE nPos <= nLen
      nAt := hb_At( "=", cData, nPos )
      IF nAt == 0
         cRet += SubStr( cData, nPos )
         EXIT
      ENDIF
      cRet += SubStr( cData, nPos, nAt - nPos )
      cHex := SubStr( cData, nAt + 1, 2 )
      DO CASE
      CASE Left( cHex, 1 ) == Chr( 13 ) .OR. Left( cHex, 1 ) == Chr( 10 )
         /* a soft line break */
         nPos := nAt + iif( cHex == CRLF, 3, 2 )
      CASE Len( cHex ) == 2 .AND. IsHexDigit( cHex )
         cRet += Chr( hb_HexToNum( cHex ) )
         nPos := nAt + 3
      OTHERWISE
         cRet += "="
         nPos := nAt + 1
      ENDCASE
   ENDDO

   RETURN cRet

STATIC FUNCTION IsHexDigit( cText )

   LOCAL cChar

   FOR EACH cChar IN Upper( cText )
      IF ! cChar $ "0123456789ABCDEF"
         RETURN .F.
      ENDIF
   NEXT

   RETURN .T.

/* URL encoding: letters, digits and -_.* stay, space becomes "+"
   (lComplete .F. keeps the reserved characters of an address). */
FUNCTION tip_URLEncode( cData, lComplete )

   LOCAL cRet := "", cChar

   IF ! HB_ISSTRING( cData )
      RETURN ""
   ENDIF
   IF ! HB_ISLOGICAL( lComplete )
      lComplete := .T.
   ENDIF

   FOR EACH cChar IN cData
      DO CASE
      CASE IsAlpha( cChar ) .AND. Asc( cChar ) < 128
         cRet += cChar
      CASE IsDigit( cChar ) .OR. cChar $ "-_.*"
         cRet += cChar
      CASE cChar == " "
         cRet += "+"
      CASE ! lComplete .AND. cChar $ ":/?#[]@!$&'()+,;="
         cRet += cChar
      OTHERWISE
         cRet += "%" + hb_NumToHex( Asc( cChar ), 2 )
      ENDCASE
   NEXT

   RETURN cRet

FUNCTION tip_URLDecode( cData )

   LOCAL cRet := "", nPos := 1, cChar
   LOCAL nLen

   IF ! HB_ISSTRING( cData )
      RETURN ""
   ENDIF
   nLen := Len( cData )
   DO WHILE nPos <= nLen
      cChar := SubStr( cData, nPos, 1 )
      DO CASE
      CASE cChar == "+"
         cRet += " "
      CASE cChar == "%" .AND. nPos + 2 <= nLen .AND. IsHexDigit( SubStr( cData, nPos + 1, 2 ) )
         cRet += Chr( hb_HexToNum( SubStr( cData, nPos + 1, 2 ) ) )
         nPos += 2
      OTHERWISE
         cRet += cChar
      ENDCASE
      nPos++
   ENDDO

   RETURN cRet

FUNCTION tip_HtmlSpecialChars( cText )

   LOCAL cRet := "", cChar

   IF ! HB_ISSTRING( cText )
      RETURN ""
   ENDIF
   FOR EACH cChar IN cText
      SWITCH cChar
      CASE "&"
         cRet += "&amp;"
         EXIT
      CASE "<"
         cRet += "&lt;"
         EXIT
      CASE ">"
         cRet += "&gt;"
         EXIT
      CASE '"'
         cRet += "&quot;"
         EXIT
      CASE "'"
         cRet += "&#039;"
         EXIT
      OTHERWISE
         cRet += cChar
      ENDSWITCH
   NEXT

   RETURN cRet

/* ---------------------------------------------------------------------
 * Mail helpers
 * ------------------------------------------------------------------ */

/* The address of "Name <user@host>" (or the text itself). */
FUNCTION tip_GetRawEmail( cAddress )

   LOCAL nStart, nEnd

   IF ! HB_ISSTRING( cAddress )
      RETURN ""
   ENDIF
   IF ( nStart := RAt( "<", cAddress ) ) > 0 .AND. ( nEnd := hb_At( ">", cAddress, nStart ) ) > 0
      RETURN AllTrim( SubStr( cAddress, nStart + 1, nEnd - nStart - 1 ) )
   ENDIF

   RETURN AllTrim( cAddress )

/* The name of "Name <user@host>" without quotes ("" without a name). */
FUNCTION tip_GetNameEmail( cAddress )

   LOCAL nStart, cName

   IF ! HB_ISSTRING( cAddress )
      RETURN ""
   ENDIF
   IF ( nStart := RAt( "<", cAddress ) ) > 0
      cName := AllTrim( Left( cAddress, nStart - 1 ) )
      IF Left( cName, 1 ) == '"' .AND. Right( cName, 1 ) == '"' .AND. Len( cName ) > 1
         cName := SubStr( cName, 2, Len( cName ) - 2 )
      ENDIF
      RETURN cName
   ENDIF

   RETURN ""

/* Date of a mail (RFC 2822): "Wed, 23 Dec 2026 10:20:30 +0100".
   xDate is a date (today by default), nTime seconds after midnight (the
   current time with today, midnight with another date). */
FUNCTION tip_TimeStamp( xDate, nTime )

   LOCAL aDays := { "Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat" }
   LOCAL aMonths := { "Jan", "Feb", "Mar", "Apr", "May", "Jun", ;
      "Jul", "Aug", "Sep", "Oct", "Nov", "Dec" }
   LOCAL nOffset := hb_UTCOffset()
   LOCAL cTime

   IF ! HB_ISDATE( xDate )
      xDate := Date()
      IF ! HB_ISNUMERIC( nTime )
         nTime := Seconds()
      ENDIF
   ENDIF
   IF ! HB_ISNUMERIC( nTime )
      nTime := 0
   ENDIF
   nTime := Int( nTime )
   cTime := StrZero( Int( nTime / 3600 ), 2 ) + ":" + StrZero( Int( nTime / 60 ) % 60, 2 ) + ":" + StrZero( nTime % 60, 2 )

   RETURN aDays[ DoW( xDate ) ] + ", " + hb_ntos( Day( xDate ) ) + " " + ;
      aMonths[ Month( xDate ) ] + " " + hb_ntos( Year( xDate ) ) + " " + cTime + " " + ;
      iif( nOffset < 0, "-", "+" ) + StrZero( Int( Abs( nOffset ) / 3600 ), 2 ) + StrZero( Int( Abs( nOffset ) / 60 ) % 60, 2 )

/* Unix permissions (the low 12 bits) from attributes of hb_vfAttrGet();
   0 when they carry none (Windows). */
FUNCTION tip_FAttrToUmask( nAttr )

   LOCAL aMap := { ;
      { 0x08000000, 0x800 }, { 0x04000000, 0x400 }, { 0x02000000, 0x200 }, ;
      { 0x01000000, 0x100 }, { 0x00800000, 0x080 }, { 0x00400000, 0x040 }, ;
      { 0x00200000, 0x020 }, { 0x00100000, 0x010 }, { 0x00080000, 0x008 }, ;
      { 0x00040000, 0x004 }, { 0x00020000, 0x002 }, { 0x00010000, 0x001 } }
   LOCAL aBit, nMask := 0

   IF ! HB_ISNUMERIC( nAttr )
      RETURN 0
   ENDIF
   FOR EACH aBit IN aMap
      IF hb_bitAnd( nAttr, aBit[ 1 ] ) != 0
         nMask += aBit[ 2 ]
      ENDIF
   NEXT

   RETURN nMask

FUNCTION __tip_FAttrToUmask( nAttr )
   RETURN tip_FAttrToUmask( nAttr )

STATIC FUNCTION MimeTable()

   STATIC s_hTypes

   IF s_hTypes == NIL
      s_hTypes := { ;
         "txt" => "text/plain", "text" => "text/plain", "log" => "text/plain", ;
         "csv" => "text/csv", "htm" => "text/html", "html" => "text/html", ;
         "css" => "text/css", "xml" => "text/xml", "rtf" => "text/rtf", ;
         "ics" => "text/calendar", "vcf" => "text/vcard", ;
         "js" => "application/javascript", "json" => "application/json", ;
         "pdf" => "application/pdf", "zip" => "application/zip", ;
         "gz" => "application/gzip", "tgz" => "application/gzip", ;
         "7z" => "application/x-7z-compressed", "rar" => "application/vnd.rar", ;
         "tar" => "application/x-tar", "exe" => "application/octet-stream", ;
         "bin" => "application/octet-stream", "dll" => "application/octet-stream", ;
         "doc" => "application/msword", "dot" => "application/msword", ;
         "xls" => "application/vnd.ms-excel", "ppt" => "application/vnd.ms-powerpoint", ;
         "docx" => "application/vnd.openxmlformats-officedocument.wordprocessingml.document", ;
         "xlsx" => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet", ;
         "pptx" => "application/vnd.openxmlformats-officedocument.presentationml.presentation", ;
         "odt" => "application/vnd.oasis.opendocument.text", ;
         "ods" => "application/vnd.oasis.opendocument.spreadsheet", ;
         "dbf" => "application/x-dbf", "eml" => "message/rfc822", ;
         "p7s" => "application/pkcs7-signature", "p7m" => "application/pkcs7-mime", ;
         "isdoc" => "application/xml", "isdocx" => "application/zip", ;
         "gif" => "image/gif", "jpg" => "image/jpeg", "jpeg" => "image/jpeg", ;
         "jpe" => "image/jpeg", "png" => "image/png", "bmp" => "image/bmp", ;
         "tif" => "image/tiff", "tiff" => "image/tiff", "ico" => "image/x-icon", ;
         "svg" => "image/svg+xml", "webp" => "image/webp", ;
         "mp3" => "audio/mpeg", "wav" => "audio/wav", "ogg" => "audio/ogg", ;
         "mp4" => "video/mp4", "avi" => "video/x-msvideo", "mpg" => "video/mpeg", ;
         "mpeg" => "video/mpeg", "mov" => "video/quicktime" }
   ENDIF

   RETURN s_hTypes

/* The MIME type of a file name by its extension. */
FUNCTION tip_FileNameMimeType( cFileName, cDefault )

   LOCAL cExt := Lower( SubStr( hb_FNameExt( iif( HB_ISSTRING( cFileName ), cFileName, "" ) ), 2 ) )
   LOCAL hTypes := MimeTable()

   IF ! HB_ISSTRING( cDefault )
      cDefault := "unknown"
   ENDIF

   RETURN iif( hb_HHasKey( hTypes, cExt ), hTypes[ cExt ], cDefault )

/* The MIME type of data by its first bytes. */
FUNCTION tip_MimeType( cData, cDefault )

   IF ! HB_ISSTRING( cDefault )
      cDefault := "unknown"
   ENDIF
   IF ! HB_ISSTRING( cData )
      RETURN cDefault
   ENDIF

   DO CASE
   CASE hb_LeftEq( cData, "%PDF" )
      RETURN "application/pdf"
   CASE hb_LeftEq( cData, "GIF8" )
      RETURN "image/gif"
   CASE hb_LeftEq( cData, Chr( 0x89 ) + "PNG" )
      RETURN "image/png"
   CASE hb_LeftEq( cData, Chr( 0xFF ) + Chr( 0xD8 ) )
      RETURN "image/jpeg"
   CASE hb_LeftEq( cData, "BM" )
      RETURN "image/bmp"
   CASE hb_LeftEq( cData, "II*" + Chr( 0 ) ) .OR. hb_LeftEq( cData, "MM" + Chr( 0 ) + "*" )
      RETURN "image/tiff"
   CASE hb_LeftEq( cData, "PK" + Chr( 3 ) + Chr( 4 ) )
      RETURN "application/zip"
   CASE hb_LeftEq( cData, Chr( 0x1F ) + Chr( 0x8B ) )
      RETURN "application/gzip"
   CASE hb_LeftEq( cData, "MZ" )
      RETURN "application/octet-stream"
   CASE hb_LeftEq( cData, Chr( 0xD0 ) + Chr( 0xCF ) + Chr( 0x11 ) + Chr( 0xE0 ) )
      RETURN "application/msword"
   CASE hb_LeftEq( Lower( LTrim( cData ) ), "<!doctype html" ) .OR. hb_LeftEq( Lower( LTrim( cData ) ), "<html" )
      RETURN "text/html"
   CASE hb_LeftEq( LTrim( cData ), "<?xml" )
      RETURN "text/xml"
   ENDCASE

   RETURN cDefault

/* The MIME type of a file: by its contents, then by its name. */
FUNCTION tip_FileMimeType( cFileName, cDefault )

   LOCAL nFile, cData := Space( 64 ), nLen, cType

   IF ! HB_ISSTRING( cDefault )
      cDefault := "unknown"
   ENDIF
   IF ( nFile := FOpen( cFileName ) ) == F_ERROR
      RETURN tip_FileNameMimeType( cFileName, cDefault )
   ENDIF
   nLen := FRead( nFile, @cData, Len( cData ) )
   FClose( nFile )
   cType := tip_MimeType( Left( cData, nLen ), "" )

   RETURN iif( Empty( cType ), tip_FileNameMimeType( cFileName, cDefault ), cType )

/* A header text with non-ASCII characters as an encoded word (RFC 2047). */
FUNCTION __tip_EncodeWord( cText, cCharset )

   LOCAL cChar

   IF ! HB_ISSTRING( cText )
      RETURN ""
   ENDIF
   FOR EACH cChar IN cText
      IF Asc( cChar ) >= 128 .OR. Asc( cChar ) < 32
         RETURN "=?" + cCharset + "?B?" + hb_base64Encode( cText ) + "?="
      ENDIF
   NEXT

   RETURN cText

/* One address with an encoded name. */
STATIC FUNCTION EncodeAddress( cAddress, cCharset )

   LOCAL cName := tip_GetNameEmail( cAddress )
   LOCAL cMail := tip_GetRawEmail( cAddress )

   IF Empty( cName )
      RETURN iif( "<" $ cAddress, "<" + cMail + ">", cMail )
   ENDIF
   cName := __tip_EncodeWord( cName, cCharset )
   IF ! hb_LeftEq( cName, "=?" ) .AND. hb_AScan( { ",", ";", ".", "(", ")", ":", "@" }, {| c | c $ cName } ) > 0
      cName := '"' + cName + '"'
   ENDIF

   RETURN cName + " <" + cMail + ">"

/* Addresses (a string with commas or an array) as a header value. */
FUNCTION __tip_Addresses( xList, cCharset )

   LOCAL aList, cRet := "", cItem

   DO CASE
   CASE HB_ISARRAY( xList )
      aList := xList
   CASE HB_ISSTRING( xList )
      aList := hb_ATokens( xList, "," )
   OTHERWISE
      RETURN ""
   ENDCASE
   FOR EACH cItem IN aList
      IF HB_ISSTRING( cItem ) .AND. ! Empty( cItem )
         cRet += iif( Empty( cRet ), "", ", " ) + EncodeAddress( AllTrim( cItem ), cCharset )
      ENDIF
   NEXT

   RETURN cRet

/* ---------------------------------------------------------------------
 * TIPMail: a mail message or one MIME part
 * ------------------------------------------------------------------ */

CREATE CLASS TIPMail

   EXPORTED:

   VAR hHeaders
   VAR aAttachments INIT {}
   VAR aReceived    INIT {}
   VAR cBody        INIT ""
   VAR oEncoder
   VAR cCharset     INIT "UTF-8"
   VAR nAttachPos   INIT 1
   VAR cBoundary

   METHOD New( cBody, xEncoder )
   METHOD SetBody( cBody )
   METHOD GetBody()
   METHOD GetRawBody() INLINE ::cBody
   METHOD SetEncoder( xEncoder )
   METHOD SetCharset( cCharset )
   METHOD FromString( cMail, cBoundary, nPos )
   METHOD ToString()
   METHOD HeadersToString()
   METHOD GetFieldPart( cField )
   METHOD GetFieldOption( cField, cOption )
   METHOD SetFieldPart( cField, cValue )
   METHOD SetFieldOption( cField, cOption, cValue )
   METHOD GetContentType() INLINE ::GetFieldPart( "Content-Type" )
   METHOD GetCharEncoding() INLINE ::GetFieldOption( "Content-Type", "charset" )
   METHOD Attach( oSubPart )
   METHOD NextAttachment()
   METHOD CountAttachments() INLINE Len( ::aAttachments )
   METHOD GetAttachment()
   METHOD ResetAttachment() INLINE ( ::nAttachPos := 1, NIL )
   METHOD MakeBoundary()
   METHOD IsMultiPart()
   METHOD GetMultiParts( aParts )
   METHOD SetHeader( cSubject, cFrom, xTo, xCC, xBCC )
   METHOD AttachFile( cFileName )
   METHOD DetachFile( cPath )
   METHOD GetFileName()

ENDCLASS

METHOD New( cBody, xEncoder ) CLASS TIPMail

   ::hHeaders := { => }
   hb_HCaseMatch( ::hHeaders, .F. )
   ::aAttachments := {}
   ::aReceived := {}
   IF xEncoder != NIL
      ::SetEncoder( xEncoder )
   ENDIF
   IF HB_ISSTRING( cBody )
      ::SetBody( cBody )
   ENDIF

   RETURN Self

METHOD SetEncoder( xEncoder ) CLASS TIPMail

   IF HB_ISSTRING( xEncoder )
      ::oEncoder := tip_GetEncoder( xEncoder )
   ELSE
      ::oEncoder := xEncoder
   ENDIF
   IF HB_ISOBJECT( ::oEncoder )
      ::hHeaders[ "Content-Transfer-Encoding" ] := ::oEncoder:cName
   ENDIF

   RETURN .T.

METHOD SetCharset( cCharset ) CLASS TIPMail

   IF HB_ISSTRING( cCharset ) .AND. ! Empty( cCharset )
      ::cCharset := cCharset
   ENDIF

   RETURN .T.

/* The body as given (not encoded); it is encoded by ToString(). */
METHOD SetBody( cBody ) CLASS TIPMail

   ::cBody := iif( HB_ISSTRING( cBody ), cBody, "" )

   RETURN .T.

METHOD GetBody() CLASS TIPMail
   RETURN ::cBody

METHOD Attach( oSubPart ) CLASS TIPMail

   IF ! HB_ISOBJECT( oSubPart )
      RETURN .F.
   ENDIF
   IF ! ::IsMultiPart()
      ::MakeBoundary()
   ENDIF
   AAdd( ::aAttachments, oSubPart )

   RETURN .T.

METHOD NextAttachment() CLASS TIPMail

   IF ::nAttachPos > Len( ::aAttachments )
      RETURN NIL
   ENDIF

   RETURN ::aAttachments[ ::nAttachPos++ ]

METHOD GetAttachment() CLASS TIPMail

   IF ::nAttachPos > Len( ::aAttachments )
      RETURN NIL
   ENDIF

   RETURN ::aAttachments[ ::nAttachPos ]

METHOD MakeBoundary() CLASS TIPMail

   IF Empty( ::cBoundary )
      ::cBoundary := "=_0" + hb_NumToHex( hb_RandomInt( 0x10000000, 0x7FFFFFFF ), 8 ) + ;
         hb_NumToHex( hb_RandomInt( 0x10000000, 0x7FFFFFFF ), 8 ) + "_rHarbour"
   ENDIF
   ::hHeaders[ "MIME-Version" ] := "1.0"
   IF ! hb_LeftEq( Lower( ::GetFieldPart( "Content-Type" ) ), "multipart/" )
      ::hHeaders[ "Content-Type" ] := "multipart/mixed"
   ENDIF
   ::SetFieldOption( "Content-Type", "boundary", ::cBoundary )
   IF hb_HHasKey( ::hHeaders, "Content-Transfer-Encoding" )
      hb_HDel( ::hHeaders, "Content-Transfer-Encoding" )
   ENDIF

   RETURN ::cBoundary

METHOD IsMultiPart() CLASS TIPMail
   RETURN Len( ::aAttachments ) > 0 .OR. hb_LeftEq( Lower( ::GetFieldPart( "Content-Type" ) ), "multipart/" )

METHOD GetMultiParts( aParts ) CLASS TIPMail

   LOCAL oPart

   IF ! HB_ISARRAY( aParts )
      aParts := {}
   ENDIF
   FOR EACH oPart IN ::aAttachments
      IF oPart:IsMultiPart()
         oPart:GetMultiParts( aParts )
      ELSE
         AAdd( aParts, oPart )
      ENDIF
   NEXT

   RETURN aParts

/* The first part of a header value (before ";"). */
METHOD GetFieldPart( cField ) CLASS TIPMail

   LOCAL cValue, nPos

   IF ! hb_HHasKey( ::hHeaders, cField )
      RETURN ""
   ENDIF
   cValue := ::hHeaders[ cField ]
   IF ( nPos := At( ";", cValue ) ) > 0
      cValue := Left( cValue, nPos - 1 )
   ENDIF

   RETURN AllTrim( cValue )

/* An option name=value of a header value, without quotes. */
METHOD GetFieldOption( cField, cOption ) CLASS TIPMail

   LOCAL cItem, nPos, cValue

   IF ! hb_HHasKey( ::hHeaders, cField )
      RETURN ""
   ENDIF
   FOR EACH cItem IN hb_ATokens( ::hHeaders[ cField ], ";", .T. )
      IF cItem:__enumIndex() > 1 .AND. ( nPos := At( "=", cItem ) ) > 0 .AND. ;
            Lower( AllTrim( Left( cItem, nPos - 1 ) ) ) == Lower( cOption )
         cValue := AllTrim( SubStr( cItem, nPos + 1 ) )
         IF Left( cValue, 1 ) == '"' .AND. Right( cValue, 1 ) == '"' .AND. Len( cValue ) > 1
            cValue := SubStr( cValue, 2, Len( cValue ) - 2 )
         ENDIF
         RETURN cValue
      ENDIF
   NEXT

   RETURN ""

METHOD SetFieldPart( cField, cValue ) CLASS TIPMail

   LOCAL cOld, nPos

   IF hb_HHasKey( ::hHeaders, cField ) .AND. ( nPos := At( ";", cOld := ::hHeaders[ cField ] ) ) > 0
      ::hHeaders[ cField ] := cValue + SubStr( cOld, nPos )
   ELSE
      ::hHeaders[ cField ] := cValue
   ENDIF

   RETURN .T.

METHOD SetFieldOption( cField, cOption, cValue ) CLASS TIPMail

   LOCAL aItems, cItem, nPos, lFound := .F., cRet

   IF ! hb_HHasKey( ::hHeaders, cField )
      RETURN .F.
   ENDIF
   aItems := hb_ATokens( ::hHeaders[ cField ], ";", .T. )
   FOR EACH cItem IN aItems
      IF cItem:__enumIndex() > 1 .AND. ( nPos := At( "=", cItem ) ) > 0 .AND. ;
            Lower( AllTrim( Left( cItem, nPos - 1 ) ) ) == Lower( cOption )
         aItems[ cItem:__enumIndex() ] := " " + cOption + '="' + cValue + '"'
         lFound := .T.
      ENDIF
   NEXT
   IF ! lFound
      AAdd( aItems, " " + cOption + '="' + cValue + '"' )
   ENDIF
   cRet := ""
   FOR EACH cItem IN aItems
      cRet += iif( cItem:__enumIndex() > 1, ";", "" ) + iif( cItem:__enumIndex() > 1, " " + AllTrim( cItem ), AllTrim( cItem ) )
   NEXT
   ::hHeaders[ cField ] := cRet

   RETURN .T.

/* Subject, From, To and Cc (Bcc is not written into the message). */
METHOD SetHeader( cSubject, cFrom, xTo, xCC, xBCC ) CLASS TIPMail

   HB_SYMBOL_UNUSED( xBCC )

   IF HB_ISSTRING( cSubject )
      ::hHeaders[ "Subject" ] := __tip_EncodeWord( cSubject, ::cCharset )
   ENDIF
   IF HB_ISSTRING( cFrom ) .AND. ! Empty( cFrom )
      ::hHeaders[ "From" ] := __tip_Addresses( cFrom, ::cCharset )
   ENDIF
   IF ! Empty( xTo )
      ::hHeaders[ "To" ] := __tip_Addresses( xTo, ::cCharset )
   ENDIF
   IF ! Empty( xCC )
      ::hHeaders[ "Cc" ] := __tip_Addresses( xCC, ::cCharset )
   ENDIF

   RETURN .T.

METHOD HeadersToString() CLASS TIPMail

   LOCAL cRet := "", nPos, cKey, cValue

   FOR EACH cValue IN ::aReceived
      cRet += "Received: " + cValue + CRLF
   NEXT
   FOR nPos := 1 TO Len( ::hHeaders )
      cKey := hb_HKeyAt( ::hHeaders, nPos )
      cValue := hb_HValueAt( ::hHeaders, nPos )
      IF HB_ISSTRING( cValue )
         cRet += cKey + ": " + cValue + CRLF
      ENDIF
   NEXT

   RETURN cRet

METHOD ToString() CLASS TIPMail

   LOCAL cRet, oPart, cBody

   IF ::IsMultiPart()
      ::MakeBoundary()
   ELSEIF HB_ISOBJECT( ::oEncoder )
      ::hHeaders[ "Content-Transfer-Encoding" ] := ::oEncoder:cName
   ENDIF
   IF HB_ISOBJECT( ::oEncoder ) .AND. ! ::IsMultiPart() .AND. hb_HHasKey( ::hHeaders, "Content-Type" ) .AND. ;
         hb_LeftEq( Lower( ::GetFieldPart( "Content-Type" ) ), "text/" ) .AND. Empty( ::GetFieldOption( "Content-Type", "charset" ) )
      ::SetFieldOption( "Content-Type", "charset", ::cCharset )
   ENDIF

   cRet := ::HeadersToString() + CRLF

   cBody := ::cBody
   IF HB_ISOBJECT( ::oEncoder ) .AND. ! ::IsMultiPart()
      cBody := ::oEncoder:Encode( cBody )
   ENDIF
   IF ! Empty( cBody )
      cRet += cBody
      IF ! Right( cBody, 2 ) == CRLF
         cRet += CRLF
      ENDIF
   ENDIF

   IF ::IsMultiPart()
      IF Empty( cBody )
         cRet += "This is a multi-part message in MIME format." + CRLF
      ENDIF
      FOR EACH oPart IN ::aAttachments
         cRet += CRLF + "--" + ::cBoundary + CRLF + oPart:ToString()
      NEXT
      cRet += CRLF + "--" + ::cBoundary + "--" + CRLF
   ENDIF

   RETURN cRet

/* Reads a message (or a part) from text: headers, body and the parts of
   a multipart body. Returns the position after it, 0 on an error. */
METHOD FromString( cMail, cBoundary, nPos ) CLASS TIPMail

   LOCAL nEnd, cHeaders, cLine, cName, nColon, cBody, cSub, nFrom, nTo, oPart, cLast := ""

   IF ! HB_ISSTRING( cMail )
      RETURN 0
   ENDIF
   IF ! HB_ISNUMERIC( nPos ) .OR. nPos < 1
      nPos := 1
   ENDIF
   ::hHeaders := { => }
   hb_HCaseMatch( ::hHeaders, .F. )
   ::aAttachments := {}
   ::aReceived := {}

   cMail := StrTran( SubStr( cMail, nPos ), CRLF, Chr( 10 ) )
   cMail := StrTran( cMail, Chr( 10 ), CRLF )
   IF hb_LeftEq( cMail, CRLF )
      nEnd := 1
      cHeaders := ""
   ELSEIF ( nEnd := At( CRLF + CRLF, cMail ) ) > 0
      cHeaders := Left( cMail, nEnd - 1 )
      nEnd += 2
   ELSE
      cHeaders := cMail
      nEnd := Len( cMail ) - 1
   ENDIF

   FOR EACH cLine IN hb_ATokens( cHeaders, CRLF )
      IF ( Left( cLine, 1 ) == " " .OR. Left( cLine, 1 ) == Chr( 9 ) ) .AND. ! Empty( cLast )
         IF cLast == "Received"
            ::aReceived[ Len( ::aReceived ) ] += " " + AllTrim( cLine )
         ELSE
            ::hHeaders[ cLast ] += " " + AllTrim( cLine )
         ENDIF
      ELSEIF ( nColon := At( ":", cLine ) ) > 0
         cName := AllTrim( Left( cLine, nColon - 1 ) )
         IF Lower( cName ) == "received"
            AAdd( ::aReceived, AllTrim( SubStr( cLine, nColon + 1 ) ) )
            cLast := "Received"
         ELSE
            ::hHeaders[ cName ] := AllTrim( SubStr( cLine, nColon + 1 ) )
            cLast := cName
         ENDIF
      ENDIF
   NEXT

   cBody := SubStr( cMail, nEnd + 2 )
   IF HB_ISSTRING( cBoundary ) .AND. ! Empty( cBoundary ) .AND. ( nTo := At( CRLF + "--" + cBoundary, CRLF + cBody ) ) > 0
      cBody := Left( cBody, nTo - 1 )
      IF Right( cBody, 2 ) == CRLF
         cBody := Left( cBody, Len( cBody ) - 2 )
      ENDIF
   ENDIF

   IF hb_HHasKey( ::hHeaders, "Content-Transfer-Encoding" )
      ::oEncoder := tip_GetEncoder( ::hHeaders[ "Content-Transfer-Encoding" ] )
   ENDIF
   IF ! Empty( ::GetFieldOption( "Content-Type", "charset" ) )
      ::cCharset := ::GetFieldOption( "Content-Type", "charset" )
   ENDIF

   IF hb_LeftEq( Lower( ::GetFieldPart( "Content-Type" ) ), "multipart/" ) .AND. ;
         ! Empty( cSub := ::GetFieldOption( "Content-Type", "boundary" ) )
      ::cBoundary := cSub
      ::oEncoder := NIL
      nFrom := At( "--" + cSub, cBody )
      ::cBody := iif( nFrom > 1, Left( cBody, nFrom - 1 ), "" )
      DO WHILE nFrom > 0
         nFrom += Len( cSub ) + 2
         IF SubStr( cBody, nFrom, 2 ) == "--"
            EXIT
         ENDIF
         IF SubStr( cBody, nFrom, 2 ) == CRLF
            nFrom += 2
         ENDIF
         nTo := hb_At( CRLF + "--" + cSub, cBody, nFrom )
         oPart := TIPMail():New()
         oPart:FromString( SubStr( cBody, nFrom, iif( nTo > 0, nTo - nFrom, Len( cBody ) ) ), cSub )
         AAdd( ::aAttachments, oPart )
         nFrom := iif( nTo > 0, nTo + 2, 0 )
      ENDDO
   ELSE
      ::cBody := iif( HB_ISOBJECT( ::oEncoder ), ::oEncoder:Decode( cBody ), cBody )
   ENDIF

   RETURN nPos + Len( cMail )

/* The file name of an attachment (Content-Disposition, then
   Content-Type name). */
METHOD GetFileName() CLASS TIPMail

   LOCAL cName := ::GetFieldOption( "Content-Disposition", "filename" )

   IF Empty( cName )
      cName := ::GetFieldOption( "Content-Type", "name" )
   ENDIF

   RETURN cName

METHOD AttachFile( cFileName ) CLASS TIPMail

   LOCAL cData, oAttach, cType, cName

   IF ! HB_ISSTRING( cFileName ) .OR. ! hb_FileExists( cFileName )
      RETURN .F.
   ENDIF
   cData := hb_MemoRead( cFileName )
   cName := hb_FNameNameExt( cFileName )
   cType := tip_FileMimeType( cFileName, "application/octet-stream" )
   oAttach := TIPMail():New()
   oAttach:SetCharset( ::cCharset )
   oAttach:SetEncoder( iif( hb_LeftEq( cType, "text/" ), "quoted-printable", "base64" ) )
   oAttach:hHeaders[ "Content-Type" ] := cType + '; name="' + cName + '"'
   oAttach:hHeaders[ "Content-Disposition" ] := 'attachment; filename="' + cName + '"'
   oAttach:SetBody( cData )

   RETURN ::Attach( oAttach )

METHOD DetachFile( cPath ) CLASS TIPMail

   LOCAL cName := ::GetFileName()

   IF Empty( cName )
      RETURN .F.
   ENDIF
   IF HB_ISSTRING( cPath ) .AND. ! Empty( cPath )
      cName := hb_DirSepAdd( cPath ) + cName
   ENDIF

   RETURN hb_MemoWrit( cName, ::GetBody() )

/* ---------------------------------------------------------------------
 * tip_MailAssemble() and tip_MailSend()
 * ------------------------------------------------------------------ */

STATIC FUNCTION ToCP( xData, cCP )

   LOCAL nPos

   IF Empty( cCP )
      RETURN xData
   ENDIF
   DO CASE
   CASE HB_ISSTRING( xData )
      RETURN hb_Translate( xData,, cCP )
   CASE HB_ISARRAY( xData )
      xData := AClone( xData )
      FOR nPos := 1 TO Len( xData )
         IF HB_ISSTRING( xData[ nPos ] )
            xData[ nPos ] := hb_Translate( xData[ nPos ],, cCP )
         ENDIF
      NEXT
   ENDCASE

   RETURN xData

/* The text of a mail message with attachments (aFiles: file names or
   { cName, [cData], [cMimeType] }). */
FUNCTION tip_MailAssemble( cFrom, xTo, xCC, cBody, cSubject, aFiles, nPriority, ;
      lRead, cReplyTo, cCharset, cEncoding, lBodyHTML, bSMIME )

   LOCAL oMail, oPart, xFile, cName, cData, cType, nAttr, cCP, cSigned

   IF ! HB_ISSTRING( cFrom ) .OR. Empty( cFrom ) .OR. Empty( xTo ) .OR. ;
         ! ( HB_ISSTRING( xTo ) .OR. HB_ISARRAY( xTo ) )
      RETURN ""
   ENDIF
   hb_default( @cBody, "" )
   hb_default( @cSubject, "" )
   hb_default( @aFiles, {} )
   nPriority := Int( hb_defaultValue( nPriority, 3 ) )
   hb_default( @lRead, .F. )
   hb_default( @cReplyTo, "" )
   hb_default( @cCharset, "UTF-8" )
   hb_default( @cEncoding, "quoted-printable" )
   hb_default( @lBodyHTML, .F. )

   IF Upper( cCharset ) == "UTF-8"
      cCP := "UTF8"
   ELSEIF hb_cdpExists( Lower( cCharset ) )
      cCP := hb_cdpUniID( Lower( cCharset ) )
   ENDIF
   IF ! Right( cBody, 2 ) == CRLF
      cBody += CRLF
   ENDIF
   xTo := ToCP( xTo, cCP )
   xCC := ToCP( xCC, cCP )
   cFrom := ToCP( cFrom, cCP )
   cBody := ToCP( cBody, cCP )
   cSubject := ToCP( cSubject, cCP )

   oMail := TIPMail():New()
   oMail:SetCharset( cCharset )
   IF Empty( aFiles )
      oMail:SetEncoder( cEncoding )
      oMail:hHeaders[ "Content-Type" ] := iif( lBodyHTML, "text/html", "text/plain" ) + "; charset=" + cCharset
      oMail:SetBody( cBody )
   ELSE
      oPart := TIPMail():New()
      oPart:SetCharset( cCharset )
      oPart:SetEncoder( cEncoding )
      oPart:hHeaders[ "Content-Type" ] := iif( lBodyHTML, "text/html", "text/plain" ) + "; charset=" + cCharset
      oPart:SetBody( cBody )
      oMail:Attach( oPart )
      FOR EACH xFile IN aFiles
         cType := NIL
         nAttr := 0
         DO CASE
         CASE HB_ISSTRING( xFile )
            cName := xFile
            cData := hb_MemoRead( cName )
            hb_vfAttrGet( cName, @nAttr )
         CASE HB_ISARRAY( xFile ) .AND. Len( xFile ) >= 2
            cName := xFile[ 1 ]
            IF HB_ISSTRING( xFile[ 2 ] )
               cData := xFile[ 2 ]
               hb_default( @cName, "unnamed" )
            ELSEIF HB_ISSTRING( cName )
               cData := hb_MemoRead( cName )
               hb_vfAttrGet( cName, @nAttr )
            ELSE
               LOOP
            ENDIF
            IF Len( xFile ) >= 3 .AND. HB_ISSTRING( xFile[ 3 ] )
               cType := xFile[ 3 ]
            ENDIF
         OTHERWISE
            LOOP
         ENDCASE
         IF cType == NIL
            cType := tip_FileNameMimeType( cName, "application/octet-stream" )
         ENDIF
         cName := ToCP( cName, cCP )
         oPart := TIPMail():New()
         oPart:SetCharset( cCharset )
         oPart:SetEncoder( iif( hb_LeftEq( cType, "text/" ), cEncoding, "base64" ) )
         IF cType == "text/html"
            cType += "; charset=" + cCharset
            IF ! Right( cData, 2 ) == CRLF
               cData += CRLF
            ENDIF
         ENDIF
         cType += '; name="' + __tip_EncodeWord( hb_FNameNameExt( cName ), cCharset ) + '"'
         IF ( nAttr := tip_FAttrToUmask( nAttr ) ) != 0
            cType += '; x-unix-mode="' + hb_NumToHex( nAttr, 4 ) + '"'
         ENDIF
         oPart:hHeaders[ "Content-Type" ] := cType
         oPart:hHeaders[ "Content-Disposition" ] := 'attachment; filename="' + __tip_EncodeWord( hb_FNameNameExt( cName ), cCharset ) + '"'
         oPart:SetBody( cData )
         oMail:Attach( oPart )
      NEXT
   ENDIF

   IF HB_ISEVALITEM( bSMIME ) .AND. HB_ISSTRING( cSigned := Eval( bSMIME, oMail:ToString() ) )
      oMail := TIPMail():New()
      oMail:SetCharset( cCharset )
   ELSE
      cSigned := NIL
   ENDIF

   oMail:SetHeader( cSubject, cFrom, xTo, xCC )
   oMail:hHeaders[ "Date" ] := tip_TimeStamp()
   oMail:hHeaders[ "MIME-Version" ] := "1.0"
   IF ! Empty( cReplyTo )
      oMail:hHeaders[ "Reply-To" ] := cReplyTo
   ENDIF
   IF lRead
      oMail:hHeaders[ "Disposition-Notification-To" ] := tip_GetRawEmail( cFrom )
   ENDIF
   IF nPriority != 3
      oMail:hHeaders[ "X-Priority" ] := hb_ntos( nPriority )
   ENDIF

   RETURN iif( cSigned != NIL, oMail:HeadersToString() + cSigned, oMail:ToString() )

/* Recipients of a string with commas or an array, as bare addresses
   joined by commas. */
STATIC FUNCTION RawList( xList )

   LOCAL aList, cRet := "", cItem

   DO CASE
   CASE HB_ISARRAY( xList )
      aList := xList
   CASE HB_ISSTRING( xList )
      aList := hb_ATokens( xList, "," )
   OTHERWISE
      RETURN ""
   ENDCASE
   FOR EACH cItem IN aList
      IF HB_ISSTRING( cItem ) .AND. ! Empty( cItem )
         cRet += iif( Empty( cRet ), "", "," ) + tip_GetRawEmail( AllTrim( cItem ) )
      ENDIF
   NEXT

   RETURN cRet

/* Sends a mail through SMTP (with optional POP before SMTP, SSL/TLS and
   authentication). Same parameters as tip_MailSend() of Harbour. */
FUNCTION tip_MailSend( cServer, nPort, cFrom, xTo, xCC, xBCC, cBody, cSubject, ;
      aFiles, cUser, cPass, cPopServer, nPriority, lRead, ;
      xTrace, lPopAuth, lNoAuth, nTimeOut, cReplyTo, ;
      lSSL, cSMTPPass, cCharset, cEncoding, cClientHost )

   LOCAL cTo, cCC, cBCC, oUrl, oPop, oSmtp, lAuthTLS := .F., lConnect := .F., cMail, lOk, lHTML

   IF Empty( cServer )
      cServer := NIL
   ENDIF
   IF Empty( nPort )
      nPort := NIL
   ENDIF
   hb_default( @cServer, "localhost" )
   hb_default( @cUser, "" )
   hb_default( @cPass, "" )
   hb_default( @nPort, 25 )
   hb_default( @lPopAuth, .T. )
   hb_default( @lNoAuth, .F. )
   hb_default( @nTimeOut, 10000 )
   hb_default( @lSSL, .F. )
   hb_default( @cSMTPPass, cPass )

   cTo := RawList( xTo )
   IF Empty( cTo )
      RETURN .F.
   ENDIF
   cCC := RawList( xCC )
   cBCC := RawList( xBCC )

   /* POP before SMTP */
   IF HB_ISSTRING( cPopServer ) .AND. ! Empty( cPopServer ) .AND. lPopAuth
      oUrl := TUrl():New( iif( lSSL, "pop3s://", "pop://" ) + cPopServer + "/" )
      oUrl:cUserid := cUser
      oUrl:cPassword := cPass
      oPop := TIPClientPOP():New( oUrl, xTrace )
      oPop:nConnTimeout := nTimeOut
      IF ! oPop:Open()
         RETURN .F.
      ENDIF
      oPop:Close()
   ENDIF

   oUrl := TUrl():New( iif( lSSL, "smtps://", "smtp://" ) + cServer )
   oUrl:nPort := nPort
   oUrl:cUserid := cUser
   oUrl:cPassword := cSMTPPass
   oUrl:cFile := cTo + iif( Empty( cCC ), "", "," + cCC ) + iif( Empty( cBCC ), "", "," + cBCC )

   oSmtp := TIPClientSMTP():New( oUrl, xTrace,, cClientHost )
   oSmtp:nConnTimeout := nTimeOut

   IF ! lNoAuth
      IF oSmtp:OpenSecure( , lSSL )
         lAuthTLS := oSmtp:lTLS
         IF ( oSmtp:lAuthLogin .AND. oSmtp:Auth( cUser, cSMTPPass ) ) .OR. ;
               ( oSmtp:lAuthPlain .AND. oSmtp:AuthPlain( cUser, cSMTPPass ) )
            lConnect := .T.
         ENDIF
      ENDIF
      IF ! lConnect
         oSmtp:Close()
         oSmtp := TIPClientSMTP():New( oUrl, xTrace,, cClientHost )
         oSmtp:nConnTimeout := nTimeOut
      ENDIF
   ENDIF
   IF ! lConnect .AND. ! oSmtp:Open( NIL, lAuthTLS )
      oSmtp:Close()
      RETURN .F.
   ENDIF

   /* the name of an existing HTML file: its contents as an HTML body */
   lHTML := .F.
   IF HB_ISSTRING( cBody ) .AND. hb_AScan( { ".htm", ".html" }, Lower( hb_FNameExt( cBody ) ),,, .T. ) > 0 .AND. hb_FileExists( cBody )
      cBody := hb_MemoRead( cBody )
      lHTML := .T.
   ENDIF

   oSmtp:oUrl:cUserid := tip_GetRawEmail( cFrom )
   cMail := tip_MailAssemble( cFrom, xTo, xCC, cBody, cSubject, aFiles, nPriority, lRead, ;
      cReplyTo, cCharset, cEncoding, lHTML )
   lOk := oSmtp:Write( cMail ) > 0
   IF lOk
      lOk := oSmtp:Commit()
   ENDIF
   oSmtp:Close()

   RETURN lOk

/* The older name of tip_MailSend(). */
FUNCTION hb_SendMail( cServer, nPort, cFrom, xTo, xCC, xBCC, cBody, cSubject, ;
      aFiles, cUser, cPass, cPopServer, nPriority, lRead, ;
      xTrace, lPopAuth, lNoAuth, nTimeOut, cReplyTo, ;
      lSSL, cSMTPPass, cCharset, cEncoding, cClientHost )
   RETURN tip_MailSend( cServer, nPort, cFrom, xTo, xCC, xBCC, cBody, cSubject, ;
      aFiles, cUser, cPass, cPopServer, nPriority, lRead, ;
      xTrace, lPopAuth, lNoAuth, nTimeOut, cReplyTo, ;
      lSSL, cSMTPPass, cCharset, cEncoding, cClientHost )

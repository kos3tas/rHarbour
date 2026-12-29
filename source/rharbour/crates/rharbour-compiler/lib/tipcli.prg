/*
 * TIP protocol clients of the rHarbour library: TIPClientSMTP,
 * TIPClientPOP, TIPClientHTTP and TIPClientFTP (base class TIPClient in
 * tip.prg).
 *
 * Written for rHarbour; names and parameters follow the hbtip library of
 * Harbour 3.2.
 */
/*
 * SPDX-License-Identifier: GPL-2.0-or-later
 *
 * Parts of this file come from Harbour (contrib/hbtip/smtpcli.prg,
 * popcli.prg, httpcli.prg, ftpcli.prg) and were changed for rHarbour in
 * 2026:
 *
 * Copyright 2003 Giancarlo Niccolai <gian@niccolai.ws>
 * Copyright 2005 Rafa Carmona
 * Copyright 2007 Hannes Ziegler <hz AT knowlexbase.com>
 * Copyright 2007 Patrick Mast <patrick/dot/mast/at/xharbour.com>
 * Copyright 2007 Toninho@fwi
 * Copyright 2007 miguelangel@marchuet.net
 * Copyright 2009 Viktor Szakats (vszakats.net/harbour)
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
 * SMTP (RFC 5321), SMTPS, STARTTLS, AUTH LOGIN/PLAIN/CRAM-MD5
 * ------------------------------------------------------------------ */

CREATE CLASS TIPClientSMTP INHERIT TIPClient

   EXPORTED:

   VAR lAuthLogin   INIT .F.
   VAR lAuthPlain   INIT .F.
   VAR lAuthCramMD5 INIT .F.
   VAR lTLS         INIT .F.
   VAR cClientHost  INIT "localhost"
   VAR aCapabilities INIT {}
   VAR lLineStart   INIT .T.

   METHOD New( oUrl, xTrace, oCredentials, cClientHost )
   METHOD Open( cUrl, lTLS )
   METHOD OpenSecure( cUrl, lSSL )
   METHOD GetOk()
   METHOD Hello()
   METHOD StartTLS()
   METHOD Close()
   METHOD Commit()
   METHOD Quit()
   METHOD Mail( cFrom )
   METHOD Rcpt( cTo )
   METHOD Data( cData )
   METHOD Auth( cUser, cPass )
   METHOD AuthPlain( cUser, cPass )
   METHOD AuthCramMD5( cUser, cPass )
   METHOD Write( cData, nLen, lCommit )
   METHOD ServerSuportSecure( lAuthPlain, lAuthLogin )
   METHOD SendMail( oTIPMail )

ENDCLASS

METHOD New( oUrl, xTrace, oCredentials, cClientHost ) CLASS TIPClientSMTP

   ::super:New( oUrl, xTrace, oCredentials )
   ::nDefaultPort := iif( ::lSSL, 465, 25 )
   ::nConnTimeout := 50000
   IF HB_ISSTRING( cClientHost ) .AND. ! Empty( cClientHost )
      ::cClientHost := cClientHost
   ENDIF

   RETURN Self

/* Reads a reply (all lines of a multiline one); .T. for codes 2xx and
   3xx. ::cReply is the last line. */
METHOD GetOk() CLASS TIPClientSMTP

   LOCAL cLine

   ::aCapabilities := {}
   DO WHILE .T.
      cLine := ::RecvLine()
      IF cLine == NIL
         ::cReply := ""
         RETURN .F.
      ENDIF
      AAdd( ::aCapabilities, SubStr( cLine, 5 ) )
      IF ! SubStr( cLine, 4, 1 ) == "-"
         EXIT
      ENDIF
   ENDDO
   ::cReply := cLine

   RETURN Left( cLine, 1 ) $ "23"

/* EHLO (HELO when the server does not know it); reads what the server
   offers. */
METHOD Hello() CLASS TIPClientSMTP

   LOCAL cItem, cUpper

   ::lAuthLogin := .F.
   ::lAuthPlain := .F.
   ::lAuthCramMD5 := .F.
   ::SendLine( "EHLO " + ::cClientHost )
   IF ! ::GetOk()
      ::SendLine( "HELO " + ::cClientHost )
      RETURN ::GetOk()
   ENDIF
   FOR EACH cItem IN ::aCapabilities
      cUpper := Upper( cItem )
      IF hb_LeftEq( cUpper, "AUTH" )
         ::lAuthLogin := ::lAuthLogin .OR. " LOGIN" $ cUpper .OR. "=LOGIN" $ cUpper
         ::lAuthPlain := ::lAuthPlain .OR. " PLAIN" $ cUpper .OR. "=PLAIN" $ cUpper
         ::lAuthCramMD5 := ::lAuthCramMD5 .OR. "CRAM-MD5" $ cUpper
      ELSEIF hb_LeftEq( cUpper, "STARTTLS" )
         ::lTLS := .T.
      ENDIF
   NEXT

   RETURN .T.

METHOD StartTLS() CLASS TIPClientSMTP

   ::SendLine( "STARTTLS" )
   IF ! ::GetOk() .OR. ! ::ActivateSSL()
      RETURN .F.
   ENDIF

   RETURN ::Hello()

/* Connects and greets; with lTLS STARTTLS is used. */
METHOD Open( cUrl, lTLS ) CLASS TIPClientSMTP

   IF ! ::super:Open( cUrl )
      RETURN .F.
   ENDIF
   IF ! ::GetOk() .OR. ! ::Hello()
      RETURN .F.
   ENDIF
   IF HB_ISLOGICAL( lTLS ) .AND. lTLS .AND. ! hb_inetIsTLS( ::SocketCon )
      RETURN ::StartTLS()
   ENDIF

   RETURN .T.

/* Connects (with SSL at once for lSSL), greets and uses STARTTLS when
   the server offers it; ::lAuthLogin/::lAuthPlain/::lTLS tell what the
   server offers. */
METHOD OpenSecure( cUrl, lSSL ) CLASS TIPClientSMTP

   IF HB_ISLOGICAL( lSSL ) .AND. lSSL
      ::EnableSSL( .T. )
      IF ::nDefaultPort == 25
         ::nDefaultPort := 465
      ENDIF
   ENDIF
   IF ! ::super:Open( cUrl )
      RETURN .F.
   ENDIF
   IF ! ::GetOk() .OR. ! ::Hello()
      RETURN .F.
   ENDIF
   IF ::lTLS .AND. ! hb_inetIsTLS( ::SocketCon )
      RETURN ::StartTLS()
   ENDIF

   RETURN .T.

METHOD ServerSuportSecure( lAuthPlain, lAuthLogin ) CLASS TIPClientSMTP

   lAuthPlain := ::lAuthPlain
   lAuthLogin := ::lAuthLogin

   RETURN ::lAuthPlain .OR. ::lAuthLogin

/* AUTH LOGIN; "&at;" in the user name stands for "@". */
METHOD Auth( cUser, cPass ) CLASS TIPClientSMTP

   cUser := StrTran( hb_defaultValue( cUser, "" ), "&at;", "@" )
   ::SendLine( "AUTH LOGIN" )
   IF ! ::GetOk()
      RETURN .F.
   ENDIF
   ::Log( ">>", "(user)" )
   ::InetSendAll( ::SocketCon, hb_base64Encode( cUser ) + CRLF )
   IF ! ::GetOk()
      RETURN .F.
   ENDIF
   ::Log( ">>", "(password)" )
   ::InetSendAll( ::SocketCon, hb_base64Encode( hb_defaultValue( cPass, "" ) ) + CRLF )

   RETURN ::GetOk() .AND. hb_LeftEq( ::cReply, "2" )

METHOD AuthPlain( cUser, cPass ) CLASS TIPClientSMTP

   cUser := StrTran( hb_defaultValue( cUser, "" ), "&at;", "@" )
   ::Log( ">>", "AUTH PLAIN (credentials)" )
   ::InetSendAll( ::SocketCon, "AUTH PLAIN " + ;
      hb_base64Encode( Chr( 0 ) + cUser + Chr( 0 ) + hb_defaultValue( cPass, "" ) ) + CRLF )

   RETURN ::GetOk() .AND. hb_LeftEq( ::cReply, "2" )

METHOD AuthCramMD5( cUser, cPass ) CLASS TIPClientSMTP

   LOCAL cChallenge

   cUser := StrTran( hb_defaultValue( cUser, "" ), "&at;", "@" )
   ::SendLine( "AUTH CRAM-MD5" )
   IF ! ::GetOk()
      RETURN .F.
   ENDIF
   cChallenge := hb_base64Decode( SubStr( ::cReply, 5 ) )
   ::Log( ">>", "(response)" )
   ::InetSendAll( ::SocketCon, hb_base64Encode( cUser + " " + ;
      hb_HMAC_MD5( cChallenge, hb_defaultValue( cPass, "" ) ) ) + CRLF )

   RETURN ::GetOk() .AND. hb_LeftEq( ::cReply, "2" )

METHOD Mail( cFrom ) CLASS TIPClientSMTP

   ::SendLine( "MAIL FROM:<" + tip_GetRawEmail( cFrom ) + ">" )

   RETURN ::GetOk()

METHOD Rcpt( cTo ) CLASS TIPClientSMTP

   ::SendLine( "RCPT TO:<" + tip_GetRawEmail( cTo ) + ">" )

   RETURN ::GetOk()

/* DATA; with a text it is sent and ended at once. */
METHOD Data( cData ) CLASS TIPClientSMTP

   ::SendLine( "DATA" )
   IF ! ::GetOk()
      RETURN .F.
   ENDIF
   ::lLineStart := .T.
   IF HB_ISSTRING( cData ) .AND. ! Empty( cData )
      ::bInitialized := .T.
      ::Write( cData )
      RETURN ::Commit()
   ENDIF

   RETURN .T.

/* The message text: the first call sends MAIL FROM (::oUrl:cUserid),
   RCPT TO (the addresses in ::oUrl:cFile, separated by commas) and DATA.
   Lines starting with a dot get another one. */
METHOD Write( cData, nLen, lCommit ) CLASS TIPClientSMTP

   LOCAL cTo, cOut, nRet

   IF ! ::bInitialized
      IF Empty( ::oUrl:cUserid ) .OR. Empty( ::oUrl:cFile )
         RETURN -1
      ENDIF
      IF ! ::Mail( ::oUrl:cUserid )
         RETURN -1
      ENDIF
      FOR EACH cTo IN hb_ATokens( ::oUrl:cFile, "," )
         IF ! Empty( cTo ) .AND. ! ::Rcpt( AllTrim( cTo ) )
            RETURN -1
         ENDIF
      NEXT
      IF ! ::Data()
         RETURN -1
      ENDIF
      ::bInitialized := .T.
   ENDIF

   IF HB_ISNUMERIC( nLen ) .AND. nLen > 0
      cData := Left( cData, nLen )
   ENDIF
   cOut := StrTran( cData, CRLF + ".", CRLF + ".." )
   IF ::lLineStart .AND. Left( cOut, 1 ) == "."
      cOut := "." + cOut
   ENDIF
   IF ! Empty( cData )
      ::lLineStart := Right( cData, 2 ) == CRLF
   ENDIF
   ::Log( ">>", "(" + hb_ntos( Len( cData ) ) + " bytes of data)" )
   nRet := ::InetSendAll( ::SocketCon, cOut )
   ::nLastWrite := iif( nRet == Len( cOut ), Len( cData ), nRet )
   IF ::nLastWrite > 0
      ::nWrite += ::nLastWrite
   ENDIF
   IF HB_ISLOGICAL( lCommit ) .AND. lCommit
      ::Commit()
   ENDIF

   RETURN ::nLastWrite

/* Ends the message text; .T. when the server took it. */
METHOD Commit() CLASS TIPClientSMTP

   IF ! ::bInitialized
      RETURN .F.
   ENDIF
   ::bInitialized := .F.
   ::InetSendAll( ::SocketCon, iif( ::lLineStart, "", CRLF ) + "." + CRLF )
   ::Log( ">>", "." )

   RETURN ::GetOk()

METHOD Quit() CLASS TIPClientSMTP

   ::SendLine( "QUIT" )

   RETURN ::GetOk()

METHOD Close() CLASS TIPClientSMTP

   IF ::isOpen .AND. ::SocketCon != NIL
      ::InetTimeOut( ::SocketCon )
      ::Quit()
   ENDIF

   RETURN ::super:Close()

/* Sends a TIPMail object to its From, To, Cc and Bcc addresses. */
METHOD SendMail( oTIPMail ) CLASS TIPClientSMTP

   LOCAL cTo := "", cField

   IF ! ::isOpen
      RETURN .F.
   ENDIF
   ::oUrl:cUserid := tip_GetRawEmail( oTIPMail:hHeaders[ "From" ] )
   FOR EACH cField IN { "To", "Cc", "Bcc" }
      IF hb_HHasKey( oTIPMail:hHeaders, cField )
         cTo += iif( Empty( cTo ), "", "," ) + oTIPMail:hHeaders[ cField ]
      ENDIF
   NEXT
   ::oUrl:cFile := cTo

   RETURN ::Write( oTIPMail:ToString() ) > 0 .AND. ::Commit()

/* ---------------------------------------------------------------------
 * POP3 (RFC 1939), POP3S
 * ------------------------------------------------------------------ */

CREATE CLASS TIPClientPOP INHERIT TIPClient

   EXPORTED:

   METHOD New( oUrl, xTrace, oCredentials )
   METHOD Open( cUrl )
   METHOD OpenDigest( cUrl )
   METHOD Close( lAutoQuit )
   METHOD GetOk()
   METHOD Quit()
   METHOD Noop()
   METHOD Rset()
   METHOD Stat()
   METHOD List( nMsgId )
   METHOD UIDL( nMsgId )
   METHOD Retrieve( nMsgId, nLen )
   METHOD Top( nMsgId, nLines )
   METHOD Delete( nMsgId )
   METHOD Read( nLen )
   METHOD CountMail()
   METHOD RetrieveAll( lDelete )
   METHOD GetMultiLine()

ENDCLASS

METHOD New( oUrl, xTrace, oCredentials ) CLASS TIPClientPOP

   ::super:New( oUrl, xTrace, oCredentials )
   ::nDefaultPort := iif( ::lSSL, 995, 110 )
   ::nConnTimeout := 10000

   RETURN Self

/* One reply line; .T. for "+OK". */
METHOD GetOk() CLASS TIPClientPOP

   LOCAL cLine := ::RecvLine()

   ::cReply := iif( cLine == NIL, "", cLine )

   RETURN hb_LeftEq( ::cReply, "+OK" )

/* The lines of a multiline reply up to the line with a dot, with CR LF
   after each and the doubled dots undone; NIL on an error. */
METHOD GetMultiLine() CLASS TIPClientPOP

   LOCAL cRet := "", cLine, nRet := 0

   DO WHILE .T.
      cLine := hb_inetRecvLine( ::SocketCon, @nRet, 1048576 )
      IF nRet <= 0
         RETURN NIL
      ENDIF
      IF cLine == "."
         EXIT
      ENDIF
      IF hb_LeftEq( cLine, "." )
         cLine := SubStr( cLine, 2 )
      ENDIF
      cRet += cLine + CRLF
   ENDDO
   ::Log( "<<", "(" + hb_ntos( Len( cRet ) ) + " bytes)" )

   RETURN cRet

/* USER and PASS ("&at;" in the user name stands for "@"). */
METHOD Open( cUrl ) CLASS TIPClientPOP

   IF ! ::super:Open( cUrl )
      RETURN .F.
   ENDIF
   IF ! ::GetOk()
      RETURN .F.
   ENDIF
   IF Empty( ::oUrl:cUserid )
      RETURN .T.
   ENDIF
   ::SendLine( "USER " + StrTran( ::oUrl:cUserid, "&at;", "@" ) )
   IF ! ::GetOk()
      RETURN .F.
   ENDIF
   ::SendLine( "PASS " + ::oUrl:cPassword )

   RETURN ::GetOk()

/* APOP with the time stamp of the greeting. */
METHOD OpenDigest( cUrl ) CLASS TIPClientPOP

   LOCAL nStart, nEnd

   IF ! ::super:Open( cUrl )
      RETURN .F.
   ENDIF
   IF ! ::GetOk()
      RETURN .F.
   ENDIF
   nStart := At( "<", ::cReply )
   nEnd := hb_At( ">", ::cReply, nStart )
   IF nStart == 0 .OR. nEnd == 0
      RETURN .F.
   ENDIF
   ::SendLine( "APOP " + StrTran( ::oUrl:cUserid, "&at;", "@" ) + " " + ;
      hb_MD5( SubStr( ::cReply, nStart, nEnd - nStart + 1 ) + ::oUrl:cPassword ) )

   RETURN ::GetOk()

METHOD Quit() CLASS TIPClientPOP

   ::SendLine( "QUIT" )

   RETURN ::GetOk()

METHOD Close( lAutoQuit ) CLASS TIPClientPOP

   IF ::isOpen .AND. ::SocketCon != NIL .AND. hb_defaultValue( lAutoQuit, .T. )
      ::Quit()
   ENDIF

   RETURN ::super:Close()

METHOD Noop() CLASS TIPClientPOP

   ::SendLine( "NOOP" )

   RETURN ::GetOk()

METHOD Rset() CLASS TIPClientPOP

   ::SendLine( "RSET" )

   RETURN ::GetOk()

/* STAT: the reply ("+OK count size"), NIL on an error. */
METHOD Stat() CLASS TIPClientPOP

   ::SendLine( "STAT" )

   RETURN iif( ::GetOk(), ::cReply, NIL )

/* LIST: the listing (one "number size" per line), or the reply for one
   message; NIL on an error. */
METHOD List( nMsgId ) CLASS TIPClientPOP

   IF HB_ISNUMERIC( nMsgId )
      ::SendLine( "LIST " + hb_ntos( nMsgId ) )
      RETURN iif( ::GetOk(), ::cReply, NIL )
   ENDIF
   ::SendLine( "LIST" )
   IF ! ::GetOk()
      RETURN NIL
   ENDIF

   RETURN ::GetMultiLine()

METHOD UIDL( nMsgId ) CLASS TIPClientPOP

   IF HB_ISNUMERIC( nMsgId )
      ::SendLine( "UIDL " + hb_ntos( nMsgId ) )
      RETURN iif( ::GetOk(), ::cReply, NIL )
   ENDIF
   ::SendLine( "UIDL" )
   IF ! ::GetOk()
      RETURN NIL
   ENDIF

   RETURN ::GetMultiLine()

/* RETR: the whole message; NIL on an error. */
METHOD Retrieve( nMsgId, nLen ) CLASS TIPClientPOP

   LOCAL cRet

   ::SendLine( "RETR " + hb_ntos( nMsgId ) )
   IF ! ::GetOk()
      RETURN NIL
   ENDIF
   cRet := ::GetMultiLine()
   IF cRet != NIL .AND. HB_ISNUMERIC( nLen ) .AND. nLen > 0
      cRet := Left( cRet, nLen )
   ENDIF

   RETURN cRet

/* TOP: the headers (and nLines lines of the body). */
METHOD Top( nMsgId, nLines ) CLASS TIPClientPOP

   ::SendLine( "TOP " + hb_ntos( nMsgId ) + " " + hb_ntos( hb_defaultValue( nLines, 0 ) ) )
   IF ! ::GetOk()
      RETURN NIL
   ENDIF

   RETURN ::GetMultiLine()

METHOD Delete( nMsgId ) CLASS TIPClientPOP

   ::SendLine( "DELE " + hb_ntos( nMsgId ) )

   RETURN ::GetOk()

/* The message named by ::oUrl:cFile (its number), or the listing. */
METHOD Read( nLen ) CLASS TIPClientPOP

   IF Empty( ::oUrl:cFile )
      RETURN ::List()
   ENDIF

   RETURN ::Retrieve( Val( ::oUrl:cFile ), nLen )

METHOD CountMail() CLASS TIPClientPOP

   LOCAL cStat := ::Stat()

   IF cStat == NIL
      RETURN -1
   ENDIF

   RETURN Val( SubStr( cStat, 5 ) )

/* All messages as TIPMail objects (deleted on the server with
   lDelete). */
METHOD RetrieveAll( lDelete ) CLASS TIPClientPOP

   LOCAL aMails := {}, nCount := ::CountMail(), nMsg, cMail, oMail

   FOR nMsg := 1 TO nCount
      IF ( cMail := ::Retrieve( nMsg ) ) == NIL
         EXIT
      ENDIF
      oMail := TIPMail():New()
      oMail:FromString( cMail )
      AAdd( aMails, oMail )
      IF hb_defaultValue( lDelete, .F. )
         ::Delete( nMsg )
      ENDIF
   NEXT

   RETURN aMails

/* ---------------------------------------------------------------------
 * HTTP/1.1 (RFC 9112), HTTPS
 * ------------------------------------------------------------------ */

CREATE CLASS TIPClientHTTP INHERIT TIPClient

   EXPORTED:

   VAR cMethod       INIT ""
   VAR nReplyCode    INIT 0
   VAR cReplyDescr   INIT ""
   VAR nVersion      INIT 1
   VAR nSubversion   INIT 1
   VAR bChunked      INIT .F.
   VAR hHeaders
   VAR hCookies
   VAR hFields
   VAR cUserAgent    INIT "Mozilla/3.0 (compatible; rHarbour-Tip/1.0)"
   VAR cBoundary
   VAR aAttachments  INIT {}
   VAR cConnetion    INIT "close"
   VAR cAuthMode     INIT ""
   VAR nChunkLeft    INIT 0

   METHOD New( oUrl, xTrace, oCredentials )
   METHOD Get( cQuery )
   METHOD Head( cQuery )
   METHOD Post( xPostData, cQuery )
   METHOD Put( xPostData, cQuery )
   METHOD Delete( cQuery )
   METHOD Request( cMethod, cQuery, cBody )
   METHOD ReadHeaders( lClear )
   METHOD Read( nLen )
   METHOD ReadAll()
   METHOD UseBasicAuth() INLINE ( ::cAuthMode := "Basic", NIL )
   METHOD SetCookie( cLine )
   METHOD GetCookies( cHost, cPath )
   METHOD Boundary( nType )
   METHOD Attach( cName, cFileName, cType )
   METHOD PostMultiPart( xPostData, cQuery )
   METHOD WriteAll( cFile )
   METHOD StandardFields()

ENDCLASS

METHOD New( oUrl, xTrace, oCredentials ) CLASS TIPClientHTTP

   ::super:New( oUrl, xTrace, oCredentials )
   ::nDefaultPort := iif( ::lSSL, 443, 80 )
   ::nConnTimeout := 5000
   ::hHeaders := { => }
   hb_HCaseMatch( ::hHeaders, .F. )
   ::hCookies := { => }
   ::hFields := { => }
   hb_HCaseMatch( ::hFields, .F. )
   ::aAttachments := {}

   RETURN Self

/* The header lines of a request (Host, User-Agent, authorization,
   cookies, ::hFields). */
METHOD StandardFields() CLASS TIPClientHTTP

   LOCAL cRet, nPos, nPort, cCookies

   nPort := iif( ::oUrl:nPort > 0, ::oUrl:nPort, ::nDefaultPort )
   cRet := "Host: " + ::oUrl:cServer + iif( nPort == ::nDefaultPort, "", ":" + hb_ntos( nPort ) ) + CRLF
   IF ! hb_HHasKey( ::hFields, "User-Agent" )
      cRet += "User-Agent: " + ::cUserAgent + CRLF
   ENDIF
   IF ! hb_HHasKey( ::hFields, "Connection" )
      cRet += "Connection: " + ::cConnetion + CRLF
   ENDIF
   IF ! Empty( ::oUrl:cUserid ) .AND. ! hb_HHasKey( ::hFields, "Authorization" )
      cRet += "Authorization: Basic " + hb_base64Encode( ::oUrl:cUserid + ":" + ::oUrl:cPassword ) + CRLF
   ENDIF
   cCookies := ::GetCookies()
   IF ! Empty( cCookies )
      cRet += "Cookie: " + cCookies + CRLF
   ENDIF
   FOR nPos := 1 TO Len( ::hFields )
      cRet += hb_HKeyAt( ::hFields, nPos ) + ": " + __tip_AsText( hb_HValueAt( ::hFields, nPos ) ) + CRLF
   NEXT

   RETURN cRet

/* Sends a request and reads the reply headers; .T. with a reply. */
METHOD Request( cMethod, cQuery, cBody ) CLASS TIPClientHTTP

   LOCAL cHead

   IF ! ::isOpen .AND. ! ::Open()
      RETURN .F.
   ENDIF
   IF ! HB_ISSTRING( cQuery ) .OR. Empty( cQuery )
      cQuery := ::oUrl:BuildQuery()
   ENDIF
   ::cMethod := cMethod
   cHead := cMethod + " " + cQuery + " HTTP/1.1" + CRLF + ::StandardFields()
   IF HB_ISSTRING( cBody )
      IF ! hb_HHasKey( ::hFields, "Content-Type" )
         cHead += "Content-Type: application/x-www-form-urlencoded" + CRLF
      ENDIF
      cHead += "Content-Length: " + hb_ntos( Len( cBody ) ) + CRLF
   ENDIF
   ::Log( ">>", cMethod + " " + cQuery )
   IF ::InetSendAll( ::SocketCon, cHead + CRLF + iif( HB_ISSTRING( cBody ), cBody, "" ) ) <= 0
      RETURN .F.
   ENDIF
   ::bInitialized := .T.

   RETURN ::ReadHeaders()

METHOD Get( cQuery ) CLASS TIPClientHTTP
   RETURN ::Request( "GET", cQuery )

METHOD Head( cQuery ) CLASS TIPClientHTTP

   LOCAL lOk := ::Request( "HEAD", cQuery )

   ::nLength := 0
   ::bEof := .T.

   RETURN lOk

METHOD Delete( cQuery ) CLASS TIPClientHTTP
   RETURN ::Request( "DELETE", cQuery )

/* POST of form fields (a hash, { name, value } pairs or a string). */
METHOD Post( xPostData, cQuery ) CLASS TIPClientHTTP
   RETURN ::Request( "POST", cQuery, __tip_FormData( xPostData ) )

METHOD Put( xPostData, cQuery ) CLASS TIPClientHTTP
   RETURN ::Request( "PUT", cQuery, __tip_FormData( xPostData ) )

/* Reads the status line and the headers of a reply (a 100 Continue is
   skipped). */
METHOD ReadHeaders( lClear ) CLASS TIPClientHTTP

   LOCAL cLine, nPos, cName, cValue, aParts

   IF hb_defaultValue( lClear, .T. )
      ::hHeaders := { => }
      hb_HCaseMatch( ::hHeaders, .F. )
   ENDIF
   ::nLength := -1
   ::bChunked := .F.
   ::nChunkLeft := 0
   ::nRead := 0
   ::bEof := .F.

   DO WHILE .T.
      cLine := ::RecvLine()
      IF cLine == NIL
         ::cReply := ""
         RETURN .F.
      ENDIF
      ::cReply := cLine
      aParts := hb_ATokens( cLine, " " )
      IF Len( aParts ) < 2 .OR. ! hb_LeftEq( Upper( aParts[ 1 ] ), "HTTP/" )
         RETURN .F.
      ENDIF
      ::nVersion := Val( SubStr( aParts[ 1 ], 6, 1 ) )
      ::nSubversion := Val( SubStr( aParts[ 1 ], 8, 1 ) )
      ::nReplyCode := Val( aParts[ 2 ] )
      ::cReplyDescr := iif( ( nPos := At( " ", SubStr( cLine, Len( aParts[ 1 ] ) + 2 ) ) ) > 0, ;
         SubStr( cLine, Len( aParts[ 1 ] ) + 2 + nPos ), "" )
      /* the headers */
      DO WHILE .T.
         cLine := ::RecvLine()
         IF cLine == NIL
            RETURN .F.
         ENDIF
         IF Empty( cLine )
            EXIT
         ENDIF
         IF ( nPos := At( ":", cLine ) ) > 0
            cName := AllTrim( Left( cLine, nPos - 1 ) )
            cValue := AllTrim( SubStr( cLine, nPos + 1 ) )
            IF Lower( cName ) == "set-cookie"
               ::SetCookie( cValue )
            ENDIF
            IF hb_HHasKey( ::hHeaders, cName ) .AND. ! Lower( cName ) == "content-length"
               ::hHeaders[ cName ] += ", " + cValue
            ELSE
               ::hHeaders[ cName ] := cValue
            ENDIF
         ENDIF
      ENDDO
      IF ::nReplyCode != 100
         EXIT
      ENDIF
   ENDDO

   IF hb_HHasKey( ::hHeaders, "Content-Length" )
      ::nLength := Val( ::hHeaders[ "Content-Length" ] )
   ENDIF
   IF hb_HHasKey( ::hHeaders, "Transfer-Encoding" ) .AND. "chunked" $ Lower( ::hHeaders[ "Transfer-Encoding" ] )
      ::bChunked := .T.
      ::nLength := -1
   ENDIF
   IF ::nReplyCode == 204 .OR. ::nReplyCode == 304
      ::nLength := 0
   ENDIF
   IF ::nLength == 0
      ::bEof := .T.
   ENDIF

   RETURN .T.

/* The body of the reply (nLen bytes of it); the first call sends a GET
   when no request was made. NIL on an error. */
METHOD Read( nLen ) CLASS TIPClientHTTP

   LOCAL cRet := "", cChunk, cLine, nWant

   IF ! ::bInitialized
      IF ! ::Get()
         RETURN NIL
      ENDIF
   ENDIF
   IF ! ::bChunked
      RETURN ::super:Read( nLen )
   ENDIF

   /* chunked transfer coding */
   DO WHILE ! ::bEof .AND. ( ! HB_ISNUMERIC( nLen ) .OR. Len( cRet ) < nLen )
      IF ::nChunkLeft == 0
         cLine := ::RecvLine()
         IF cLine == NIL
            RETURN iif( Empty( cRet ), NIL, cRet )
         ENDIF
         IF Empty( cLine )
            LOOP
         ENDIF
         ::nChunkLeft := hb_HexToNum( AllTrim( hb_tokenGet( cLine, 1, ";" ) ) )
         IF ::nChunkLeft == 0
            /* the trailer up to the empty line */
            DO WHILE ( cLine := ::RecvLine() ) != NIL .AND. ! Empty( cLine )
            ENDDO
            ::bEof := .T.
            EXIT
         ENDIF
      ENDIF
      nWant := iif( HB_ISNUMERIC( nLen ), Min( nLen - Len( cRet ), ::nChunkLeft ), ::nChunkLeft )
      cChunk := Space( nWant )
      IF ::InetRecvAll( ::SocketCon, @cChunk, nWant ) != nWant
         RETURN iif( Empty( cRet ), NIL, cRet )
      ENDIF
      cRet += cChunk
      ::nChunkLeft -= nWant
      ::nRead += nWant
      IF ::nChunkLeft == 0
         ::RecvLine()   /* CR LF after the chunk */
      ENDIF
      IF HB_ISEVALITEM( ::exGauge )
         Eval( ::exGauge, ::nRead, ::nLength, Self )
      ENDIF
   ENDDO
   ::nLastRead := Len( cRet )

   RETURN cRet

METHOD ReadAll() CLASS TIPClientHTTP
   RETURN ::Read()

/* Writes the body of the reply into a file. */
METHOD WriteAll( cFile ) CLASS TIPClientHTTP

   LOCAL cData := ::Read()

   IF cData == NIL
      RETURN .F.
   ENDIF

   RETURN hb_MemoWrit( cFile, cData )

/* Keeps a cookie of a Set-Cookie header. */
METHOD SetCookie( cLine ) CLASS TIPClientHTTP

   LOCAL cPair := hb_tokenGet( cLine, 1, ";" ), nPos

   IF ( nPos := At( "=", cPair ) ) > 0
      ::hCookies[ AllTrim( Left( cPair, nPos - 1 ) ) ] := AllTrim( SubStr( cPair, nPos + 1 ) )
   ENDIF

   RETURN NIL

/* The kept cookies as a Cookie header value. */
METHOD GetCookies( cHost, cPath ) CLASS TIPClientHTTP

   LOCAL cRet := "", nPos

   HB_SYMBOL_UNUSED( cHost )
   HB_SYMBOL_UNUSED( cPath )

   FOR nPos := 1 TO Len( ::hCookies )
      cRet += iif( nPos > 1, "; ", "" ) + hb_HKeyAt( ::hCookies, nPos ) + "=" + hb_HValueAt( ::hCookies, nPos )
   NEXT

   RETURN cRet

/* The boundary of a multipart body (nType 0: "--" before it, 1: the bare
   boundary, 2: the closing one). */
METHOD Boundary( nType ) CLASS TIPClientHTTP

   IF Empty( ::cBoundary )
      ::cBoundary := "----------rHarbour" + hb_NumToHex( hb_RandomInt( 0x10000000, 0x7FFFFFFF ), 8 )
   ENDIF
   SWITCH hb_defaultValue( nType, 0 )
   CASE 1
      RETURN ::cBoundary
   CASE 2
      RETURN "--" + ::cBoundary + "--"
   ENDSWITCH

   RETURN "--" + ::cBoundary

METHOD Attach( cName, cFileName, cType ) CLASS TIPClientHTTP

   AAdd( ::aAttachments, { cName, cFileName, hb_defaultValue( cType, "" ) } )

   RETURN NIL

/* POST as multipart/form-data with the fields and the files of
   ::Attach(). */
METHOD PostMultiPart( xPostData, cQuery ) CLASS TIPClientHTTP

   LOCAL cBody := "", nPos, aItem, cType, hFields := { => }

   DO CASE
   CASE HB_ISHASH( xPostData )
      hFields := xPostData
   CASE HB_ISARRAY( xPostData )
      FOR EACH aItem IN xPostData
         IF HB_ISARRAY( aItem ) .AND. Len( aItem ) >= 2
            hFields[ __tip_AsText( aItem[ 1 ] ) ] := aItem[ 2 ]
         ENDIF
      NEXT
   ENDCASE
   FOR nPos := 1 TO Len( hFields )
      cBody += ::Boundary() + CRLF + 'Content-Disposition: form-data; name="' + ;
         __tip_AsText( hb_HKeyAt( hFields, nPos ) ) + '"' + CRLF + CRLF + ;
         __tip_AsText( hb_HValueAt( hFields, nPos ) ) + CRLF
   NEXT
   FOR EACH aItem IN ::aAttachments
      cType := iif( Empty( aItem[ 3 ] ), tip_FileMimeType( aItem[ 2 ], "application/octet-stream" ), aItem[ 3 ] )
      cBody += ::Boundary() + CRLF + 'Content-Disposition: form-data; name="' + aItem[ 1 ] + ;
         '"; filename="' + hb_FNameNameExt( aItem[ 2 ] ) + '"' + CRLF + ;
         "Content-Type: " + cType + CRLF + CRLF + hb_MemoRead( aItem[ 2 ] ) + CRLF
   NEXT
   cBody += ::Boundary( 2 ) + CRLF
   ::hFields[ "Content-Type" ] := "multipart/form-data; boundary=" + ::Boundary( 1 )

   RETURN ::Request( "POST", cQuery, cBody )

/* ---------------------------------------------------------------------
 * FTP (RFC 959), passive data connections; ftps:// uses AUTH TLS
 * ------------------------------------------------------------------ */

CREATE CLASS TIPClientFTP INHERIT TIPClient

   EXPORTED:

   VAR nDataPort       INIT 0
   VAR cDataServer     INIT ""
   VAR bUsePasv        INIT .T.
   VAR SocketControl
   VAR SocketData
   VAR SocketPortServer
   VAR lProtectData    INIT .F.
   VAR cTransferType   INIT "I"

   METHOD New( oUrl, xTrace, oCredentials )
   METHOD Open( cUrl )
   METHOD Close()
   METHOD GetReply()
   METHOD UserCommand( cCommand, lPasv, lReadPort, lGetReply )
   METHOD Pasv()
   METHOD DataOpen()
   METHOD DataClose()
   METHOD TransferStart( cCommand )
   METHOD Commit()
   METHOD Quit()
   METHOD NoOp()
   METHOD Type( cMode )
   METHOD Pwd()
   METHOD Cwd( cPath )
   METHOD Cdup()
   METHOD Mkd( cPath )
   METHOD Rmd( cPath )
   METHOD Dele( cPath )
   METHOD Rename( cFrom, cTo )
   METHOD Rnfr( cName )
   METHOD Rnto( cName )
   METHOD Rest( nPos )
   METHOD FileSize( cFile )
   METHOD List( cSpec )
   METHOD Nlst( cSpec )
   METHOD LS( cSpec )
   METHOD ListFiles( cSpec )
   METHOD Retr( cFile )
   METHOD Stor( cFile )
   METHOD Read( nLen )
   METHOD Write( cData, nLen, lCommit )
   METHOD UploadFile( cLocalFile, cRemoteFile )
   METHOD DownloadFile( cLocalFile, cRemoteFile )
   METHOD MPut( cFileSpec, cAttr )
   METHOD MGet( cFileSpec, cLocalPath )
   METHOD ReadAuxPort( cLocalFile )
   METHOD WriteAuxPort( cFile )

ENDCLASS

METHOD New( oUrl, xTrace, oCredentials ) CLASS TIPClientFTP

   ::super:New( oUrl, xTrace, oCredentials )
   ::nDefaultPort := 21
   ::nConnTimeout := 3000

   RETURN Self

/* A reply (all lines of a multiline one); .T. for codes 1xx to 3xx. */
METHOD GetReply() CLASS TIPClientFTP

   LOCAL cLine, cCode

   cLine := ::RecvLine()
   IF cLine == NIL
      ::cReply := ""
      RETURN .F.
   ENDIF
   IF SubStr( cLine, 4, 1 ) == "-"
      cCode := Left( cLine, 3 )
      DO WHILE ( cLine := ::RecvLine() ) != NIL .AND. ! ( Left( cLine, 3 ) == cCode .AND. SubStr( cLine, 4, 1 ) == " " )
      ENDDO
      IF cLine == NIL
         ::cReply := ""
         RETURN .F.
      ENDIF
   ENDIF
   ::cReply := cLine

   RETURN Left( cLine, 1 ) $ "123"

/* Connects and logs in (anonymous without a user); ftps:// starts TLS
   with AUTH TLS and protects the data connections. */
METHOD Open( cUrl ) CLASS TIPClientFTP

   LOCAL lTLS := ::lSSL

   ::lSSL := .F.
   IF ! ::super:Open( cUrl )
      ::SocketControl := ::SocketCon
      RETURN .F.
   ENDIF
   ::SocketControl := ::SocketCon
   IF ! ::GetReply()
      RETURN .F.
   ENDIF
   IF lTLS
      ::SendLine( "AUTH TLS" )
      IF ! ::GetReply() .OR. ! ::ActivateSSL()
         RETURN .F.
      ENDIF
      ::SendLine( "PBSZ 0" )
      ::GetReply()
      ::SendLine( "PROT P" )
      ::lProtectData := ::GetReply()
   ENDIF
   ::SendLine( "USER " + iif( Empty( ::oUrl:cUserid ), "anonymous", ::oUrl:cUserid ) )
   IF ! ::GetReply()
      RETURN .F.
   ENDIF
   IF Left( ::cReply, 3 ) == "331"
      ::SendLine( "PASS " + iif( Empty( ::oUrl:cUserid ) .AND. Empty( ::oUrl:cPassword ), "rharbour@", ::oUrl:cPassword ) )
      IF ! ::GetReply() .OR. ! hb_LeftEq( ::cReply, "2" )
         RETURN .F.
      ENDIF
   ENDIF

   RETURN ::Type( ::cTransferType )

METHOD Quit() CLASS TIPClientFTP

   ::SendLine( "QUIT" )

   RETURN ::GetReply()

METHOD Close() CLASS TIPClientFTP

   ::DataClose()
   IF ::isOpen .AND. ::SocketControl != NIL
      ::SocketCon := ::SocketControl
      ::Quit()
   ENDIF

   RETURN ::super:Close()

METHOD NoOp() CLASS TIPClientFTP

   ::SendLine( "NOOP" )

   RETURN ::GetReply()

/* TYPE: "I" binary, "A" text. */
METHOD Type( cMode ) CLASS TIPClientFTP

   cMode := Upper( hb_defaultValue( cMode, "I" ) )
   ::SendLine( "TYPE " + cMode )
   IF ! ::GetReply()
      RETURN .F.
   ENDIF
   ::cTransferType := cMode

   RETURN .T.

/* PWD: .T. and the directory in ::cReply ("257 "/path" ..."). */
METHOD Pwd() CLASS TIPClientFTP

   ::SendLine( "PWD" )

   RETURN ::GetReply()

METHOD Cwd( cPath ) CLASS TIPClientFTP

   ::SendLine( "CWD " + cPath )

   RETURN ::GetReply()

METHOD Cdup() CLASS TIPClientFTP

   ::SendLine( "CDUP" )

   RETURN ::GetReply()

METHOD Mkd( cPath ) CLASS TIPClientFTP

   ::SendLine( "MKD " + cPath )

   RETURN ::GetReply()

METHOD Rmd( cPath ) CLASS TIPClientFTP

   ::SendLine( "RMD " + cPath )

   RETURN ::GetReply()

METHOD Dele( cPath ) CLASS TIPClientFTP

   ::SendLine( "DELE " + cPath )

   RETURN ::GetReply()

METHOD Rnfr( cName ) CLASS TIPClientFTP

   ::SendLine( "RNFR " + cName )

   RETURN ::GetReply()

METHOD Rnto( cName ) CLASS TIPClientFTP

   ::SendLine( "RNTO " + cName )

   RETURN ::GetReply()

METHOD Rename( cFrom, cTo ) CLASS TIPClientFTP
   RETURN ::Rnfr( cFrom ) .AND. ::Rnto( cTo )

METHOD Rest( nPos ) CLASS TIPClientFTP

   ::SendLine( "REST " + hb_ntos( hb_defaultValue( nPos, 0 ) ) )

   RETURN ::GetReply()

/* SIZE: bytes of a remote file, -1 when unknown. */
METHOD FileSize( cFile ) CLASS TIPClientFTP

   ::SendLine( "SIZE " + cFile )
   IF ! ::GetReply() .OR. ! Left( ::cReply, 3 ) == "213"
      RETURN -1
   ENDIF

   RETURN Val( SubStr( ::cReply, 5 ) )

/* Any command; with lPasv a data connection is opened before it and with
   lReadPort its data are returned. */
METHOD UserCommand( cCommand, lPasv, lReadPort, lGetReply ) CLASS TIPClientFTP

   LOCAL cData

   IF hb_defaultValue( lPasv, .T. ) .AND. ( ! ::Pasv() .OR. ! ::DataOpen() )
      RETURN .F.
   ENDIF
   ::SendLine( cCommand )
   IF hb_defaultValue( lReadPort, .T. )
      cData := ::ReadAuxPort()
      RETURN cData
   ENDIF
   IF hb_defaultValue( lGetReply, .F. )
      RETURN ::GetReply()
   ENDIF

   RETURN .T.

/* PASV: the address of the data connection (::cDataServer,
   ::nDataPort). */
METHOD Pasv() CLASS TIPClientFTP

   LOCAL nStart, nEnd, aNum

   ::SendLine( "PASV" )
   IF ! ::GetReply() .OR. ! Left( ::cReply, 3 ) == "227"
      RETURN .F.
   ENDIF
   nStart := At( "(", ::cReply )
   nEnd := hb_At( ")", ::cReply, nStart )
   IF nStart == 0 .OR. nEnd == 0
      RETURN .F.
   ENDIF
   aNum := hb_ATokens( SubStr( ::cReply, nStart + 1, nEnd - nStart - 1 ), "," )
   IF Len( aNum ) != 6
      RETURN .F.
   ENDIF
   ::cDataServer := AllTrim( aNum[ 1 ] ) + "." + AllTrim( aNum[ 2 ] ) + "." + AllTrim( aNum[ 3 ] ) + "." + AllTrim( aNum[ 4 ] )
   /* a server behind NAT may tell no or a private address */
   IF ::cDataServer == "0.0.0.0"
      ::cDataServer := ::oUrl:cServer
   ENDIF
   ::nDataPort := Val( aNum[ 5 ] ) * 256 + Val( aNum[ 6 ] )

   RETURN .T.

/* Connects the data connection of the last PASV (TLS when protected). */
METHOD DataOpen() CLASS TIPClientFTP

   ::DataClose()
   ::SocketData := hb_inetCreate()
   hb_inetTimeout( ::SocketData, ::nConnTimeout )
   hb_inetConnect( ::cDataServer, ::nDataPort, ::SocketData )
   IF hb_inetErrorCode( ::SocketData ) != 0
      ::Log( "data connect", ::cDataServer, ::nDataPort, hb_inetErrorDesc( ::SocketData ) )
      hb_inetClose( ::SocketData )
      ::SocketData := NIL
      RETURN .F.
   ENDIF
   IF ::lProtectData .AND. ! hb_inetTLSConnect( ::SocketData, ::oUrl:cServer )
      ::Log( "data tls", hb_inetErrorDesc( ::SocketData ) )
      hb_inetClose( ::SocketData )
      ::SocketData := NIL
      RETURN .F.
   ENDIF

   RETURN .T.

METHOD DataClose() CLASS TIPClientFTP

   IF ::SocketData != NIL
      hb_inetClose( ::SocketData )
      ::SocketData := NIL
   ENDIF

   RETURN NIL

/* PASV, the command, the data connection and the 1xx reply. */
METHOD TransferStart( cCommand ) CLASS TIPClientFTP

   IF ! ::Pasv()
      RETURN .F.
   ENDIF
   IF ! ::DataOpen()
      RETURN .F.
   ENDIF
   ::SendLine( cCommand )
   IF ! ::GetReply() .OR. ! hb_LeftEq( ::cReply, "1" )
      ::DataClose()
      RETURN .F.
   ENDIF
   ::bInitialized := .T.
   ::bEof := .F.
   ::nRead := 0
   ::nWrite := 0

   RETURN .T.

/* Ends a transfer: closes the data connection and reads the 2xx reply. */
METHOD Commit() CLASS TIPClientFTP

   IF ! ::bInitialized
      RETURN .T.
   ENDIF
   ::bInitialized := .F.
   ::DataClose()

   RETURN ::GetReply() .AND. hb_LeftEq( ::cReply, "2" )

/* All data of the open data connection (into a file with cLocalFile);
   the transfer is then committed. */
METHOD ReadAuxPort( cLocalFile ) CLASS TIPClientFTP

   LOCAL cRet := "", cBuffer, nGot, nFile := F_ERROR, lOk

   IF ::SocketData == NIL
      RETURN NIL
   ENDIF
   IF HB_ISSTRING( cLocalFile ) .AND. ( nFile := FCreate( cLocalFile ) ) == F_ERROR
      ::Commit()
      RETURN NIL
   ENDIF
   DO WHILE .T.
      cBuffer := Space( ::nDefaultRcvBuffSize )
      nGot := hb_inetRecv( ::SocketData, @cBuffer, Len( cBuffer ) )
      IF nGot <= 0
         EXIT
      ENDIF
      ::nRead += nGot
      IF nFile != F_ERROR
         FWrite( nFile, cBuffer, nGot )
      ELSE
         cRet += Left( cBuffer, nGot )
      ENDIF
      IF HB_ISEVALITEM( ::exGauge )
         Eval( ::exGauge, ::nRead, ::nLength, Self )
      ENDIF
   ENDDO
   IF nFile != F_ERROR
      FClose( nFile )
   ENDIF
   lOk := nGot == 0 .AND. ::Commit()
   ::bEof := .T.

   IF ! lOk
      RETURN NIL
   ENDIF

   RETURN iif( nFile != F_ERROR, .T., cRet )

/* Sends a file over the open data connection and commits. */
METHOD WriteAuxPort( cFile ) CLASS TIPClientFTP

   LOCAL nFile, cBuffer, nGot, lOk := .T.

   IF ::SocketData == NIL .OR. ( nFile := FOpen( cFile ) ) == F_ERROR
      ::Commit()
      RETURN .F.
   ENDIF
   DO WHILE .T.
      cBuffer := Space( ::nDefaultSndBuffSize )
      nGot := FRead( nFile, @cBuffer, Len( cBuffer ) )
      IF nGot <= 0
         EXIT
      ENDIF
      IF hb_inetSendAll( ::SocketData, cBuffer, nGot ) != nGot
         lOk := .F.
         EXIT
      ENDIF
      ::nWrite += nGot
      IF HB_ISEVALITEM( ::exGauge )
         Eval( ::exGauge, ::nWrite, ::nLength, Self )
      ENDIF
   ENDDO
   FClose( nFile )

   RETURN ::Commit() .AND. lOk

/* LIST: the listing as text; NIL on an error. */
METHOD List( cSpec ) CLASS TIPClientFTP

   IF ! ::TransferStart( "LIST" + iif( Empty( cSpec ), "", " " + cSpec ) )
      RETURN NIL
   ENDIF

   RETURN ::ReadAuxPort()

METHOD Nlst( cSpec ) CLASS TIPClientFTP

   IF ! ::TransferStart( "NLST" + iif( Empty( cSpec ), "", " " + cSpec ) )
      RETURN NIL
   ENDIF

   RETURN ::ReadAuxPort()

METHOD LS( cSpec ) CLASS TIPClientFTP

   LOCAL cList := ::Nlst( cSpec )

   RETURN iif( cList == NIL, "", cList )

/* The listing as an array like Directory(): { name, size, date, time,
   attributes }. Unix and DOS listings are understood. */
METHOD ListFiles( cSpec ) CLASS TIPClientFTP

   LOCAL aFiles := {}, cList := ::List( cSpec ), cLine, aWords, nPos, cTime, dDate, nYear, cAttr
   LOCAL aMonths := { "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec" }

   IF cList == NIL
      RETURN aFiles
   ENDIF
   FOR EACH cLine IN hb_ATokens( StrTran( cList, Chr( 13 ), "" ), Chr( 10 ) )
      aWords := hb_ATokens( AllTrim( cLine ), " " )
      FOR nPos := Len( aWords ) TO 1 STEP -1
         IF Empty( aWords[ nPos ] )
            hb_ADel( aWords, nPos, .T. )
         ENDIF
      NEXT
      DO CASE
      CASE Len( aWords ) >= 9 .AND. Left( aWords[ 1 ], 1 ) $ "-dlbcps"
         /* unix: perms links owner group size month day year|time name */
         nYear := Year( Date() )
         cTime := "00:00:00"
         IF ":" $ aWords[ 8 ]
            cTime := aWords[ 8 ] + ":00"
         ELSE
            nYear := Val( aWords[ 8 ] )
         ENDIF
         nPos := AScan( aMonths, Lower( aWords[ 6 ] ) )
         dDate := hb_SToD( StrZero( nYear, 4 ) + StrZero( Max( nPos, 1 ), 2 ) + StrZero( Val( aWords[ 7 ] ), 2 ) )
         cAttr := iif( Left( aWords[ 1 ], 1 ) == "d", "D", "" )
         cLine := AllTrim( SubStr( cLine, At( aWords[ 8 ], cLine, At( aWords[ 7 ], cLine, At( aWords[ 6 ], cLine ) ) ) + Len( aWords[ 8 ] ) ) )
         AAdd( aFiles, { cLine, Val( aWords[ 5 ] ), dDate, cTime, cAttr } )
      CASE Len( aWords ) >= 4 .AND. SubStr( aWords[ 1 ], 3, 1 ) == "-"
         /* DOS: mm-dd-yy hh:mmAM <DIR>|size name */
         nYear := Val( SubStr( aWords[ 1 ], 7 ) )
         IF nYear < 100
            nYear += iif( nYear < 70, 2000, 1900 )
         ENDIF
         dDate := hb_SToD( StrZero( nYear, 4 ) + Left( aWords[ 1 ], 2 ) + SubStr( aWords[ 1 ], 4, 2 ) )
         cTime := Left( aWords[ 2 ], 5 )
         IF Upper( Right( aWords[ 2 ], 2 ) ) == "PM" .AND. Val( cTime ) < 12
            cTime := StrZero( Val( cTime ) + 12, 2 ) + SubStr( cTime, 3 )
         ELSEIF Upper( Right( aWords[ 2 ], 2 ) ) == "AM" .AND. Val( cTime ) == 12
            cTime := "00" + SubStr( cTime, 3 )
         ENDIF
         cAttr := iif( Upper( aWords[ 3 ] ) == "<DIR>", "D", "" )
         cLine := AllTrim( SubStr( cLine, At( aWords[ 3 ], cLine ) + Len( aWords[ 3 ] ) ) )
         AAdd( aFiles, { cLine, iif( cAttr == "D", 0, Val( aWords[ 3 ] ) ), dDate, cTime + ":00", cAttr } )
      ENDCASE
   NEXT

   RETURN aFiles

/* RETR: starts a download for ::Read(). */
METHOD Retr( cFile ) CLASS TIPClientFTP

   ::nLength := ::FileSize( cFile )

   RETURN ::TransferStart( "RETR " + cFile )

/* STOR: starts an upload for ::Write(). */
METHOD Stor( cFile ) CLASS TIPClientFTP

   ::nLength := -1

   RETURN ::TransferStart( "STOR " + cFile )

/* Reads from the download of ::oUrl:cFile (RETR on the first call). */
METHOD Read( nLen ) CLASS TIPClientFTP

   LOCAL cRet := "", cBuffer, nGot

   IF ! ::bInitialized
      IF ::bEof .OR. Empty( ::oUrl:cFile ) .OR. ! ::Retr( ::oUrl:cPath + ::oUrl:cFile )
         RETURN NIL
      ENDIF
   ENDIF
   DO WHILE ! HB_ISNUMERIC( nLen ) .OR. Len( cRet ) < nLen
      cBuffer := Space( iif( HB_ISNUMERIC( nLen ), Min( nLen - Len( cRet ), ::nDefaultRcvBuffSize ), ::nDefaultRcvBuffSize ) )
      nGot := hb_inetRecv( ::SocketData, @cBuffer, Len( cBuffer ) )
      IF nGot <= 0
         ::Commit()
         ::bEof := .T.
         EXIT
      ENDIF
      cRet += Left( cBuffer, nGot )
      ::nRead += nGot
   ENDDO
   ::nLastRead := Len( cRet )

   RETURN cRet

/* Writes into the upload of ::oUrl:cFile (STOR on the first call);
   ::Commit() ends it. */
METHOD Write( cData, nLen, lCommit ) CLASS TIPClientFTP

   IF ! ::bInitialized
      IF Empty( ::oUrl:cFile ) .OR. ! ::Stor( ::oUrl:cPath + ::oUrl:cFile )
         RETURN -1
      ENDIF
   ENDIF
   IF ! HB_ISNUMERIC( nLen ) .OR. nLen <= 0
      nLen := Len( cData )
   ENDIF
   ::nLastWrite := hb_inetSendAll( ::SocketData, cData, nLen )
   IF ::nLastWrite > 0
      ::nWrite += ::nLastWrite
   ENDIF
   IF HB_ISLOGICAL( lCommit ) .AND. lCommit
      ::Commit()
   ENDIF

   RETURN ::nLastWrite

/* Uploads a local file (to its own name without cRemoteFile). */
METHOD UploadFile( cLocalFile, cRemoteFile ) CLASS TIPClientFTP

   IF ! hb_FileExists( cLocalFile )
      RETURN .F.
   ENDIF
   IF ! HB_ISSTRING( cRemoteFile ) .OR. Empty( cRemoteFile )
      cRemoteFile := hb_FNameNameExt( cLocalFile )
   ENDIF
   ::nLength := hb_FSize( cLocalFile )
   IF ! ::TransferStart( "STOR " + cRemoteFile )
      RETURN .F.
   ENDIF

   RETURN ::WriteAuxPort( cLocalFile )

/* Downloads a remote file (from the local name without cRemoteFile). */
METHOD DownloadFile( cLocalFile, cRemoteFile ) CLASS TIPClientFTP

   IF ! HB_ISSTRING( cRemoteFile ) .OR. Empty( cRemoteFile )
      cRemoteFile := hb_FNameNameExt( cLocalFile )
   ENDIF
   ::nLength := ::FileSize( cRemoteFile )
   IF ! ::TransferStart( "RETR " + cRemoteFile )
      RETURN .F.
   ENDIF

   RETURN ::ReadAuxPort( cLocalFile ) != NIL

/* Uploads the local files of a mask; the names sent, separated by
   CR LF. */
METHOD MPut( cFileSpec, cAttr ) CLASS TIPClientFTP

   LOCAL aFile, cRet := "", cPath := hb_FNameDir( cFileSpec )

   FOR EACH aFile IN Directory( cFileSpec, cAttr )
      IF ! "D" $ aFile[ 5 ] .AND. ::UploadFile( cPath + aFile[ 1 ] )
         cRet += aFile[ 1 ] + CRLF
      ENDIF
   NEXT

   RETURN cRet

/* Downloads the remote files of a mask into a local directory. */
METHOD MGet( cFileSpec, cLocalPath ) CLASS TIPClientFTP

   LOCAL cList := ::Nlst( cFileSpec ), cName, cRet := ""

   IF cList == NIL
      RETURN ""
   ENDIF
   cLocalPath := iif( Empty( cLocalPath ), "", hb_DirSepAdd( cLocalPath ) )
   FOR EACH cName IN hb_ATokens( StrTran( cList, Chr( 13 ), "" ), Chr( 10 ) )
      IF ! Empty( cName ) .AND. ::DownloadFile( cLocalPath + hb_FNameNameExt( cName ), cName )
         cRet += cName + CRLF
      ENDIF
   NEXT

   RETURN cRet

/*
 * xhbcgi.prg – CGI programs of the xhb library: TCgi, TCgiFile
 * (part of the rHarbour runtime library).
 *
 * Written for rHarbour after the behavior of xHarbour. Above the original a
 * form sent as multipart/form-data is read too, which is what THtmlForm sends.
 */
/*
 * SPDX-License-Identifier: GPL-2.0-or-later
 *
 * Parts of this file come from xHarbour (source/cgi/tcgi.prg, tfile.prg)
 * and were changed for rHarbour in 2026:
 *
 * Copyright 2000 Luiz Rafael Culik <culik@sl.conex.net>
 * Copyright 2000 Manos Aspradakis <maspr@otenet.gr>
 *
 * They keep the license of xHarbour: the GNU GPL version 2 or any later
 * version, with the special exception of the Harbour Project. See the
 * files LICENSE, LICENSE-EXCEPTION and NOTICE.md.
 */

#include "hbclass.ch"
#include "fileio.ch"

#define STD_IN    0
#define STD_OUT   1
#define F_POS( h ) FSeek( h, 0, FS_RELATIVE )

STATIC s_nClass := 0
STATIC s_bCorrupt
STATIC s_cFooter := " "

CLASS TCgi FROM THtml
   DATA Server_Software
   DATA Server_Name
   DATA Gateway_Interface
   DATA Server_Protocol
   DATA Server_Port
   DATA Request_Method
   DATA Http_Accept
   DATA Http_User_Agent
   DATA Http_Referer
   DATA Path_Info
   DATA Path_Translated
   DATA Script_Name
   DATA Query_String
   DATA Remote_Host
   DATA Remote_Addr
   DATA ipAddress
   DATA Remote_User
   DATA Auth_Type
   DATA Auth_User
   DATA Auth_Pass
   DATA Content_Type
   DATA Content_Length
   DATA Annotation_Server
   DATA aQueryFields INIT {}     // { { cName, cValue }, … }

   METHOD New( cInBuffer )
   METHOD Field( cName )
   METHOD ToObject()
ENDCLASS

// Reads the request; cInBuffer replaces its fields. The result is an object
// with the fields as variables.
METHOD New( cInBuffer ) CLASS TCgi

   LOCAL cName

   FOR EACH cName IN Variables()
      __objSendMsg( Self, "_" + cName, GetEnv( Upper( cName ) ) )
   NEXT
   ::ipAddress := ::Remote_Addr

   IF cInBuffer != NIL
      ::Query_String := RTrim( cInBuffer )
   ELSEIF "POST" $ Upper( ::Request_Method )
      ::Query_String := ReadInput( Val( ::Content_Length ) )
   ENDIF
   IF cInBuffer == NIL .AND. "POST" $ Upper( ::Request_Method ) .AND. ;
      Lower( Left( ::Content_Type, 19 ) ) == "multipart/form-data"
      ::aQueryFields := MultipartFields( ::Query_String, ::Content_Type )
   ELSE
      ::Query_String := RTrim( ::Query_String )
      ::aQueryFields := QueryFields( ::Query_String )
   ENDIF

   RETURN ::ToObject()

// An object of a new class NewCgiNNN with the fields as variables. A field
// whose name the class has already is only in ::Field(): a request must not
// replace a part of the program.
METHOD ToObject() CLASS TCgi

   LOCAL oClass, oNew, aField, cName
   LOCAL hNames := { => }

   oClass := HBClass():New( "NewCgi" + StrZero( ++s_nClass, 3 ), { "TCgi" } )
   FOR EACH aField IN ::aQueryFields
      cName := Upper( aField[ 1 ] )
      IF ! ( cName == "" ) .AND. ! ( cName $ hNames ) .AND. ! __objHasMsg( Self, cName )
         hNames[ cName ] := .T.
         oClass:AddData( aField[ 1 ], aField[ 2 ], , HB_OO_CLSTP_EXPORTED )
      ENDIF
   NEXT
   oClass:Create()

   oNew := oClass:Instance()
   FOR EACH cName IN Variables()
      __objSendMsg( oNew, "_" + cName, __objSendMsg( Self, cName ) )
   NEXT
   oNew:ipAddress    := ::ipAddress
   oNew:aQueryFields := ::aQueryFields
   oNew:lCgi         := .T.
   oNew:nH           := iif( HtmlPageHandle() == NIL, STD_OUT, HtmlPageHandle() )

   RETURN oNew

METHOD Field( cName ) CLASS TCgi

   LOCAL nPos := 0

   IF HB_ISSTRING( cName )
      nPos := AScan( ::aQueryFields, {| a | Upper( a[ 1 ] ) == Upper( cName ) } )
   ENDIF

   RETURN iif( nPos > 0, ::aQueryFields[ nPos, 2 ], "" )

// Variables of the environment with the same names in the class.
STATIC FUNCTION Variables()
   RETURN { "Server_Software", "Server_Name", "Gateway_Interface", "Server_Protocol", "Server_Port", ;
      "Request_Method", "Http_Accept", "Http_User_Agent", "Http_Referer", "Path_Info", "Path_Translated", ;
      "Script_Name", "Query_String", "Remote_Host", "Remote_Addr", "Remote_User", "Auth_Type", "Auth_User", ;
      "Auth_Pass", "Content_Type", "Content_Length", "Annotation_Server" }

// The body of the request; it may come in more parts.
STATIC FUNCTION ReadInput( nLength )

   LOCAL cInput := ""
   LOCAL cPart, nRead

   DO WHILE nLength > 0
      cPart := Space( Min( nLength, 65536 ) )
      IF ( nRead := FRead( STD_IN, @cPart, Len( cPart ) ) ) <= 0
         EXIT
      ENDIF
      cInput  += Left( cPart, nRead )
      nLength -= nRead
   ENDDO

   RETURN cInput

STATIC FUNCTION QueryFields( cQuery )

   LOCAL aFields := {}
   LOCAL cItem, nPos

   FOR EACH cItem IN hb_ATokens( cQuery, "&" )
      IF ( nPos := At( "=", cItem ) ) > 1
         AAdd( aFields, { HtmlDecodeUrl( Left( cItem, nPos - 1 ) ), HtmlDecodeUrl( SubStr( cItem, nPos + 1 ) ) } )
      ENDIF
   NEXT

   RETURN aFields

STATIC FUNCTION MultipartFields( cBody, cType )

   LOCAL aFields := {}
   LOCAL nPos := At( "boundary=", Lower( cType ) )
   LOCAL cMark, cPart, cName, nNext

   IF nPos == 0
      RETURN aFields
   ENDIF
   cMark := "--" + StrTran( AllTrim( hb_ATokens( SubStr( cType, nPos + 9 ), ";" )[ 1 ] ), '"', "" )
   nPos := At( cMark, cBody )
   DO WHILE nPos > 0
      nPos += Len( cMark )
      IF ( nNext := hb_At( Chr( 13 ) + Chr( 10 ) + cMark, cBody, nPos ) ) == 0
         EXIT
      ENDIF
      cPart := SubStr( cBody, nPos, nNext - nPos )
      nPos  := nNext + 2
      nNext := At( Chr( 13 ) + Chr( 10 ) + Chr( 13 ) + Chr( 10 ), cPart )
      cName := PartName( Left( cPart, Max( nNext - 1, 0 ) ) )
      IF nNext > 0 .AND. ! ( cName == "" )
         AAdd( aFields, { cName, SubStr( cPart, nNext + 4 ) } )
      ENDIF
   ENDDO

   RETURN aFields

// name="…" of the header Content-Disposition; not filename="…".
STATIC FUNCTION PartName( cHeader )

   LOCAL nPos := At( ' name="', Lower( StrTran( cHeader, ";name=", "; name=" ) ) )

   IF nPos == 0
      RETURN ""
   ENDIF
   cHeader := SubStr( StrTran( cHeader, ";name=", "; name=" ), nPos + 7 )

   RETURN Left( cHeader, Max( At( '"', cHeader ) - 1, 0 ) )

// --- Functions ------------------------------------------------------------

// Element nRet of the list cText.
FUNCTION ParseString( cText, cDelim, nRet )

   LOCAL nCount := Len( cText ) - Len( StrTran( cText, cDelim, "" ) ) + 1
   LOCAL aItems := Array( nCount )
   LOCAL i, nPos

   FOR i := 1 TO nCount
      nPos := At( cDelim, cText )
      aItems[ i ] := iif( nPos > 0, Left( cText, nPos - 1 ), cText )
      cText := SubStr( cText, nPos + 1 )
   NEXT

   RETURN aItems[ nRet ]

// The value of "name=value".
FUNCTION CgiParseVar( cVar )

   LOCAL nPos

   cVar := HtmlDecodeUrl( cVar )
   nPos := At( "=", cVar )

   RETURN iif( nPos > 0, AllTrim( SubStr( cVar, nPos + 1 ) ), "" )

FUNCTION SetCorruptFunc( bBlock )

   IF HB_ISBLOCK( bBlock )
      s_bCorrupt := bBlock
   ENDIF

   RETURN s_bCorrupt

FUNCTION SetErrorFooter()
   RETURN s_cFooter

// --- TCgiFile -------------------------------------------------------------

CLASS TCgiFile
   DATA Buffer    INIT ""
   DATA Name      INIT ""
   DATA Handle    INIT F_ERROR
   DATA FileSize  INIT 0
   DATA BytesRead INIT 0
   DATA cPage     INIT ""
   DATA nPage     INIT 0
   DATA nPageSize INIT 1024
   DATA nRecord   INIT 0

   METHOD New( cName )
   METHOD Open( nMode )
   METHOD Create( nAttr )
   METHOD Close()           INLINE FClose( ::Handle ), ::Handle := -999
   METHOD Rename( cNew )    INLINE FRename( ::Name, cNew ) == 0
   METHOD Erase()           INLINE FErase( ::Name ) == 0
   METHOD Exists()          INLINE File( ::Name )
   METHOD Error()           INLINE FError() != 0
   METHOD Tell()            INLINE F_POS( ::Handle )
   METHOD Pointer()         INLINE F_POS( ::Handle )
   METHOD GetBuffer()       INLINE ::Buffer
   METHOD GoTop()           INLINE FSeek( ::Handle, 0 )
   METHOD GoBottom()        INLINE FSeek( ::Handle, 0, FS_END )
   METHOD Bof()             INLINE F_POS( ::Handle ) == 0
   METHOD Eof()             INLINE F_POS( ::Handle ) >= ::FileSize
   METHOD Seek( nOffset, nOrigin ) INLINE FSeek( ::Handle, nOffset, nOrigin )
   METHOD Size()
   METHOD ReadStr( nSize )  INLINE ::Buffer := FReadStr( ::Handle, nSize )
   METHOD _Read( nSize, cBuffer )
   METHOD ReadAhead( nSize, cBuffer )
   METHOD ReadLine( nSize )
   METHOD PrevLine( nSize )
   METHOD ReadByte()        INLINE ReadNumber( ::Handle, 1, {| c | Asc( c ) } )
   METHOD ReadInt()         INLINE ReadNumber( ::Handle, 2, {| c | Bin2I( c ) } )
   METHOD ReadLong()        INLINE ReadNumber( ::Handle, 4, {| c | Bin2L( c ) } )
   METHOD Write( cText, nSize ) INLINE FWrite( ::Handle, cText, nSize )
   METHOD WriteByte( nValue )   INLINE FWrite( ::Handle, Chr( nValue ), 1 ) == 1
   METHOD WriteInt( nValue )    INLINE FWrite( ::Handle, I2Bin( nValue ), 2 ) == 2
   METHOD WriteLong( nValue )   INLINE FWrite( ::Handle, L2Bin( nValue ), 4 ) == 4
   METHOD Goto( nLine )
   METHOD Skip( nLines )
   METHOD MaxPages( nPageSize )
   METHOD PrevPage( nBytes )
   METHOD NextPage( nBytes )
ENDCLASS

METHOD New( cName ) CLASS TCgiFile

   ::Name := cName

   RETURN Self

METHOD Open( nMode ) CLASS TCgiFile

   ::Handle := FOpen( ::Name, hb_defaultValue( nMode, FO_EXCLUSIVE ) )
   IF ::Handle != F_ERROR
      ::Size()
   ENDIF

   RETURN ::Handle != F_ERROR

METHOD Create( nAttr ) CLASS TCgiFile

   ::Handle := FCreate( ::Name, hb_defaultValue( nAttr, 0 ) )

   RETURN ::Handle != F_ERROR

METHOD Size() CLASS TCgiFile

   LOCAL nPos := F_POS( ::Handle )

   ::FileSize := FSeek( ::Handle, 0, FS_END )
   FSeek( ::Handle, nPos )

   RETURN ::FileSize

METHOD _Read( nSize, cBuffer ) CLASS TCgiFile

   nSize   := hb_defaultValue( nSize, 1024 )
   cBuffer := hb_defaultValue( cBuffer, Space( nSize ) )
   ::BytesRead := FRead( ::Handle, @cBuffer, nSize )
   ::Buffer    := cBuffer

   RETURN cBuffer

METHOD ReadAhead( nSize, cBuffer ) CLASS TCgiFile

   LOCAL nPos := F_POS( ::Handle )
   LOCAL cOld := ::Buffer

   cBuffer := ::_Read( nSize, cBuffer )
   ::Buffer := cOld
   FSeek( ::Handle, nPos )

   RETURN cBuffer

// The next line without its end; a line longer than nSize comes in parts.
METHOD ReadLine( nSize ) CLASS TCgiFile

   LOCAL nPos, cText, nEnd, nNext

   nSize := hb_defaultValue( nSize, 1024 )
   IF nSize <= 0
      RETURN ""
   ENDIF
   nPos  := F_POS( ::Handle )
   cText := Space( nSize )
   nEnd  := FRead( ::Handle, @cText, nSize )
   cText := Left( cText, nEnd )
   nNext := Len( cText )
   IF ( nEnd := At( Chr( 10 ), cText ) ) > 0
      nNext := nEnd
      cText := Left( cText, nEnd - 1 )
      IF Right( cText, 1 ) == Chr( 13 )
         cText := hb_StrShrink( cText )
      ENDIF
   ENDIF
   FSeek( ::Handle, nPos + nNext )
   ::Buffer := cText
   ::nRecord++

   RETURN cText

// The line before the position, which moves to its start.
METHOD PrevLine( nSize ) CLASS TCgiFile

   LOCAL nPos := F_POS( ::Handle )
   LOCAL cText, nStart, nRead

   IF nPos == 0
      RETURN ""
   ENDIF
   nStart := Max( nPos - hb_defaultValue( nSize, 256 ) - 2, 0 )
   FSeek( ::Handle, nStart )
   cText := Space( nPos - nStart )
   nRead := FRead( ::Handle, @cText, nPos - nStart )
   cText := Left( cText, nRead )
   IF Right( cText, 1 ) == Chr( 10 )
      cText := hb_StrShrink( cText )
      IF Right( cText, 1 ) == Chr( 13 )
         cText := hb_StrShrink( cText )
      ENDIF
   ENDIF
   nSize  := RAt( Chr( 10 ), cText )
   nStart += nSize
   ::Buffer := SubStr( cText, nSize + 1 )
   FSeek( ::Handle, nStart )

   RETURN ::Buffer

// Reads up to the end of line nLine; returns the former position.
METHOD Goto( nLine ) CLASS TCgiFile

   LOCAL nPos := F_POS( ::Handle )

   ::GoTop()
   IF nLine == 0
      ::nRecord := 1
   ELSEIF nLine > 0
      ::nRecord := 0
      ::Skip( nLine )
   ENDIF

   RETURN nPos

METHOD Skip( nLines ) CLASS TCgiFile

   LOCAL nPos := F_POS( ::Handle )

   nLines := hb_defaultValue( nLines, 1 )
   DO WHILE nLines-- > 0 .AND. ! ::Eof()
      ::ReadLine()
   ENDDO

   RETURN nPos

METHOD MaxPages( nPageSize ) CLASS TCgiFile
   RETURN ::Size() / hb_defaultValue( nPageSize, ::nPageSize )

METHOD PrevPage( nBytes ) CLASS TCgiFile

   LOCAL nPos

   nBytes := hb_defaultValue( nBytes, 1024 )
   IF nBytes <= 0
      RETURN ""
   ENDIF
   IF ! ::Bof()
      nPos := F_POS( ::Handle )
      nBytes := Min( nBytes, nPos )
      FSeek( ::Handle, nPos - nBytes )
      ::cPage := FReadStr( ::Handle, nBytes )
      FSeek( ::Handle, nPos - nBytes )
      ::nPage--
   ENDIF

   RETURN ::cPage

METHOD NextPage( nBytes ) CLASS TCgiFile

   nBytes := hb_defaultValue( nBytes, 1024 )
   IF nBytes <= 0
      RETURN ""
   ENDIF
   IF ! ::Eof()
      ::cPage := FReadStr( ::Handle, nBytes )
      ::nPage++
   ENDIF

   RETURN ::cPage

STATIC FUNCTION ReadNumber( nHandle, nSize, bValue )

   LOCAL cBuffer := Space( nSize )

   RETURN iif( FRead( nHandle, @cBuffer, nSize ) > 0, Eval( bValue, cBuffer ), -1 )

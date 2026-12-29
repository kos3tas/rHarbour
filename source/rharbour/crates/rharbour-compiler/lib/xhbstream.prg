// Streams of xHarbour: TStream with a reader and a writer of files, and
// their short names FileReader() and FileWriter().
/*
 * SPDX-License-Identifier: GPL-2.0-or-later
 *
 * Parts of this file come from xHarbour (source/rtl/stream.prg) and were
 * changed for rHarbour in 2026:
 *
 * Copyright 2004 Ron Pinkas <ron@ronpinkas.com>
 *
 * They keep the license of xHarbour: the GNU GPL version 2 or any later
 * version, with the special exception of the Harbour Project. See the
 * files LICENSE, LICENSE-EXCEPTION and NOTICE.md.
 */

#include "fileio.ch"
#include "hbclass.ch"

#define BUFFER_SIZE 16384
#define CLOSED -2

FUNCTION FileReader( cFile, nMode )

   RETURN TStreamFileReader():New( cFile, nMode )

FUNCTION FileWriter( cFile, nMode )

   RETURN TStreamFileWriter():New( cFile, nMode )

STATIC PROCEDURE StreamError( nCode, cWhat, aArgs )

   Throw( ErrorNew( "Stream", 0, nCode, ProcName( 1 ), cWhat, aArgs ) )

   RETURN

CLASS TStream

   DATA lCanRead  INIT .F.
   DATA lCanWrite INIT .F.
   DATA lCanSeek  INIT .F.
   DATA nLength   INIT 0
   DATA nPosition INIT 0

   METHOD Close() VIRTUAL
   METHOD Flush() VIRTUAL
   METHOD Seek( nOffset, nOrigin ) VIRTUAL
   METHOD Read( cBuffer, nOffset, nCount ) VIRTUAL
   METHOD ReadByte() VIRTUAL
   METHOD Write( cBuffer, nOffset, nCount ) VIRTUAL
   METHOD WriteByte( cByte ) VIRTUAL
   METHOD CopyTo( oTarget )

ENDCLASS

// Copies the whole stream over the target, which is cut to its length.
METHOD CopyTo( oTarget ) CLASS TStream

   LOCAL cBuffer := Space( BUFFER_SIZE )
   LOCAL nPosition := ::nPosition
   LOCAL nLeft := ::nLength
   LOCAL nRead

   IF ! oTarget:lCanWrite
      StreamError( 1001, "Target not writable.", { oTarget } )
   ENDIF

   ::Seek( 0, FS_SET )
   oTarget:Seek( 0, FS_SET )
   DO WHILE nLeft > 0
      nRead := ::Read( @cBuffer, 0, BUFFER_SIZE )
      IF nRead <= 0
         EXIT
      ENDIF
      oTarget:Write( cBuffer, 0, nRead )
      nLeft -= nRead
   ENDDO
   oTarget:Write( "", 0, 0 )
   ::Seek( nPosition, FS_SET )
   ::nPosition := nPosition

   RETURN NIL

CLASS TStreamFileReader FROM TStream

   DATA cFile
   DATA Handle

   METHOD New( cFile, nMode ) CONSTRUCTOR
   METHOD Close()
   METHOD Seek( nOffset, nOrigin )
   METHOD Read( cBuffer, nOffset, nCount )
   METHOD ReadByte()

   DESTRUCTOR Finalize

ENDCLASS

METHOD New( cFile, nMode ) CLASS TStreamFileReader

   ::lCanRead := .T.
   ::cFile := cFile
   ::Handle := FOpen( cFile, iif( nMode == NIL, FO_READWRITE, nMode ) )
   IF ::Handle <= 0
      StreamError( 1004, "Open Error: " + Str( FError() ), { cFile, nMode } )
   ENDIF
   ::nLength := FSeek( ::Handle, 0, FS_END )
   FSeek( ::Handle, 0, FS_SET )

   RETURN Self

METHOD Close() CLASS TStreamFileReader

   IF HB_ISNUMERIC( ::Handle ) .AND. ::Handle > 0
      FClose( ::Handle )
   ENDIF

   RETURN ::Handle := CLOSED

METHOD Seek( nOffset, nOrigin ) CLASS TStreamFileReader

   RETURN FSeek( ::Handle, nOffset, nOrigin )

METHOD Read( cBuffer, nOffset, nCount ) CLASS TStreamFileReader

   LOCAL nRead := FRead( ::Handle, @cBuffer, nCount, nOffset )
   ::nPosition += nRead

   RETURN nRead

METHOD ReadByte() CLASS TStreamFileReader

   LOCAL cByte := " "

   IF FRead( ::Handle, @cByte, 1 ) == 1
      ::nPosition++
      RETURN cByte
   ENDIF

   RETURN ""

METHOD PROCEDURE Finalize() CLASS TStreamFileReader

   ::Close()

   RETURN

CLASS TStreamFileWriter FROM TStream

   DATA cFile
   DATA Handle

   METHOD New( cFile, nMode ) CONSTRUCTOR
   METHOD Close()
   METHOD Seek( nOffset, nOrigin )
   METHOD Write( cBuffer, nOffset, nCount )
   METHOD WriteByte( cByte )

   DESTRUCTOR Finalize

ENDCLASS

// Opens the file, with nPosition at its end, or creates it.
METHOD New( cFile, nMode ) CLASS TStreamFileWriter

   ::lCanWrite := .T.
   ::cFile := cFile
   IF File( cFile )
      ::Handle := FOpen( cFile, iif( nMode == NIL, FO_READWRITE, nMode ) )
      IF ::Handle <= 0
         StreamError( 1004, "Open Error: " + Str( FError() ), { cFile, nMode } )
      ENDIF
      ::nPosition := ::nLength := FSeek( ::Handle, 0, FS_END )
   ELSE
      ::Handle := FCreate( cFile, iif( nMode == NIL, FC_NORMAL, nMode ) )
      IF ::Handle <= 0
         StreamError( 1004, "Create Error: " + Str( FError() ), { cFile, nMode } )
      ENDIF
   ENDIF

   RETURN Self

METHOD Close() CLASS TStreamFileWriter

   IF HB_ISNUMERIC( ::Handle ) .AND. ::Handle > 0
      FClose( ::Handle )
   ENDIF

   RETURN ::Handle := CLOSED

METHOD Seek( nOffset, nOrigin ) CLASS TStreamFileWriter

   RETURN ::nPosition := FSeek( ::Handle, nOffset, nOrigin )

METHOD Write( cBuffer, nOffset, nCount ) CLASS TStreamFileWriter

   LOCAL nWritten := FWrite( ::Handle, cBuffer, nCount, nOffset )

   ::nPosition += nWritten
   IF nWritten != nCount
      StreamError( 1003, "Write failed - written:" + Str( nWritten ) + " bytes", { cBuffer, nOffset, nCount } )
   ENDIF

   RETURN nWritten

METHOD WriteByte( cByte ) CLASS TStreamFileWriter

   LOCAL nWritten := FWrite( ::Handle, cByte, 1 )

   ::nPosition += nWritten
   IF nWritten != 1
      StreamError( 1006, "Write failed", { cByte } )
   ENDIF

   RETURN NIL

METHOD PROCEDURE Finalize() CLASS TStreamFileWriter

   ::Close()

   RETURN

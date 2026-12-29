/*
 * smtfpt.prg - converts a table with SMT memos (the SIx drivers of Clipper,
 * SIXNSX and SIXCDX) to a table with FPT memos (DBFCDX).
 *
 * The format. A memo field of a table with the version 0xE5 keeps 10 binary
 * bytes: the type (2), the length (4) and the block (4), low byte first. The
 * size of a block is at the offset 4 of the SMT file. A text (type 1) is
 * stored as it is; the other values begin with the byte of their type:
 *
 *    0 NIL      1 text: length (2), bytes      2 whole number (4)
 *    3 number: width, decimals, double (8)     4 date: julian day (4)
 *    5 logical (1)                             6 array: count (2), items
 *
 * Some files have other data over the size of a block. It is then found from
 * the memos: only the right size places them all side by side up to the end
 * of the file.
 */

#include "common.ch"
#include "dbinfo.ch"
#include "fileio.ch"
#include "dbstruct.ch"

#define SMT_VERSION   0xE5
#define FPT_VERSION   0xF5
#define BACKUP_FOLDER "smt_backup"

/* The parts of an open source. */
#define SRC_DBF       1
#define SRC_SMT       2
#define SRC_BLOCK     3   // size of a block
#define SRC_SIZE      4   // size of the SMT file
#define SRC_RECORDS   5
#define SRC_HEADER    6   // length of the DBF header
#define SRC_RECORD    7   // length of a record
#define SRC_MEMOS     8   // { { name, offset in the record, field number } }

#define CHUNK         500 // records read at once

/* .T. for a table with SMT memos. */
FUNCTION SmtIsTable( cFile )

   LOCAL nHandle := FOpen( cFile, FO_READ + FO_SHARED ), cByte := " ", nRead := 0

   IF nHandle != F_ERROR
      nRead := FRead( nHandle, @cByte, 1 )
      FClose( nHandle )
   ENDIF

   RETURN nRead == 1 .AND. Asc( cByte ) == SMT_VERSION

/* The name of the folder with the original files. */
FUNCTION SmtBackupName()

   RETURN BACKUP_FOLDER

/* Converts a table. lTest: only reads all memos, changes nothing. lSkip: a
   memo that cannot be read becomes empty instead of stopping the work.

   Returns { "note" => "" or a remark, "error" => "" or why nothing was changed, "records", "memos"
   (filled ones), "arrays", "bad" => { texts about memos not read },
   "backup" => folder }. */
FUNCTION SmtToFpt( cFile, lTest, lSkip )

   LOCAL hRet := { "error" => "", "note" => "", "records" => 0, "memos" => 0, "arrays" => 0, "bad" => {}, "backup" => "" }
   LOCAL aSrc, cTemp, oError, nArea := Select(), cSmt, cPath, cName, nBlock, nHead

   hb_default( @lTest, .F. )
   hb_default( @lSkip, .F. )
   hb_FNameSplit( cFile, @cPath, @cName )
   cSmt := FindFile( cPath, cName + ".smt" )
   cTemp := cPath + cName + "_s2f"

   TRY
      IF cSmt == ""
         Fail( "Beside the table there is no file " + cName + ".SMT." )
      ENDIF
      aSrc := OpenSource( cFile, cSmt )
      hRet[ "records" ] := aSrc[ SRC_RECORDS ]
      nHead := aSrc[ SRC_BLOCK ]
      IF nHead >= 1 .AND. nHead <= 65536
         CheckMemos( aSrc, hRet )
      ENDIF
      IF nHead < 1 .OR. nHead > 65536 .OR. Len( hRet[ "bad" ] ) > 0
         /* The size in the header is wrong when another one fits. */
         nBlock := FindBlock( aSrc )
         IF nBlock > 0 .AND. nBlock != nHead
            aSrc[ SRC_BLOCK ] := nBlock
            hRet[ "note" ] := "The SMT header is damaged, the block size " + LTrim( Str( nBlock ) ) + " was found from the stored data."
            hRet[ "memos" ] := hRet[ "arrays" ] := 0
            hRet[ "bad" ] := {}
            CheckMemos( aSrc, hRet )
         ELSEIF nHead < 1 .OR. nHead > 65536
            Fail( "The SMT file has a damaged header and the block size cannot be found from the data either." )
         ENDIF
      ENDIF
      IF Len( hRet[ "bad" ] ) > 0 .AND. ! lSkip
         Fail( "Some memos cannot be read: " + LTrim( Str( Len( hRet[ "bad" ] ) ) ) + "." )
      ENDIF
      IF ! lTest
         IF File( cTemp + ".dbf" ) .OR. File( cTemp + ".fpt" )
            Fail( "The file " + cName + "_s2f already exists, an interrupted conversion left it. Delete it." )
         ENDIF
         TRY
            WriteTable( aSrc, cTemp )
            WriteMemos( aSrc, cTemp, .F. )
            WriteMemos( aSrc, cTemp, .T. )
            WriteHead( aSrc, cTemp + ".dbf" )
         CATCH oError
            CloseTemp()
            FErase( cTemp + ".dbf" )
            FErase( cTemp + ".fpt" )
            Throw( oError )
         END
         CloseSource( aSrc )
         aSrc := NIL
         hRet[ "backup" ] := Exchange( cPath, cName, cFile, cSmt, cTemp )
      ENDIF
   CATCH oError
      hRet[ "error" ] := iif( oError:SubSystem == "SMT", oError:Description, ;
         oError:SubSystem + "/" + LTrim( Str( oError:SubCode ) ) + " " + oError:Description + " " + oError:FileName )
   FINALLY
      CloseTemp()
      IF aSrc != NIL
         CloseSource( aSrc )
      ENDIF
      dbSelectArea( nArea )
   END

   RETURN hRet

STATIC PROCEDURE Fail( cText )

   LOCAL oError := ErrorNew()

   oError:SubSystem := "SMT"
   oError:Description := cText
   Throw( oError )

   RETURN

/* A file of a folder without regard to the case of letters, "" when it is
   not there. */
STATIC FUNCTION FindFile( cPath, cName )

   LOCAL aFile

   FOR EACH aFile IN Directory( cPath + hb_osFileMask() )
      IF Lower( aFile[ 1 ] ) == Lower( cName )
         RETURN cPath + aFile[ 1 ]
      ENDIF
   NEXT

   RETURN ""

/* ------------------------------------------------------------------ */
/* The source                                                          */
/* ------------------------------------------------------------------ */

STATIC FUNCTION OpenSource( cFile, cSmt )

   LOCAL aSrc := Array( 8 ), cHead, nPos, nOffset := 1, nField := 0, cType, nLen, cName, nSize, cFault := ""

   aSrc[ SRC_DBF ] := FOpen( cFile, FO_READ + FO_EXCLUSIVE )
   IF aSrc[ SRC_DBF ] == F_ERROR
      Fail( "The table cannot be opened, another program has it open or rights are missing." )
   ENDIF
   aSrc[ SRC_SMT ] := FOpen( cSmt, FO_READ + FO_EXCLUSIVE )
   IF aSrc[ SRC_SMT ] == F_ERROR
      FClose( aSrc[ SRC_DBF ] )
      Fail( "The SMT file cannot be opened, another program has it open or rights are missing." )
   ENDIF
   nSize := FSeek( aSrc[ SRC_DBF ], 0, FS_END )
   aSrc[ SRC_SIZE ] := FSeek( aSrc[ SRC_SMT ], 0, FS_END )
   cHead := ReadAt( aSrc[ SRC_DBF ], 0, 32 )
   aSrc[ SRC_RECORDS ] := Number( cHead, 5, 4 )
   aSrc[ SRC_HEADER ] := Number( cHead, 9, 2 )
   aSrc[ SRC_RECORD ] := Number( cHead, 11, 2 )
   aSrc[ SRC_BLOCK ] := Number( ReadAt( aSrc[ SRC_SMT ], 0, 16 ), 5, 4 )
   aSrc[ SRC_MEMOS ] := {}

   DO CASE
   CASE Len( cHead ) < 32 .OR. ! Asc( cHead ) == SMT_VERSION
      cFault := "The table has no SMT memos."
   CASE aSrc[ SRC_HEADER ] < 65 .OR. aSrc[ SRC_RECORD ] < 2
      cFault := "The header of the table is damaged."
   CASE nSize < aSrc[ SRC_HEADER ] + aSrc[ SRC_RECORDS ] * aSrc[ SRC_RECORD ]
      cFault := "The table is shorter than its header says. A part of the data is missing."
   OTHERWISE
      cHead := ReadAt( aSrc[ SRC_DBF ], 0, aSrc[ SRC_HEADER ] )
      nPos := 33
      DO WHILE nPos + 31 <= Len( cHead ) .AND. ! Asc( SubStr( cHead, nPos, 1 ) ) == 13
         nField++
         cName := SubStr( cHead, nPos, 11 )
         cName := Left( cName, At( Chr( 0 ), cName + Chr( 0 ) ) - 1 )
         cType := SubStr( cHead, nPos + 11, 1 )
         nLen := Asc( SubStr( cHead, nPos + 16, 1 ) )
         IF cType == "C"
            nLen += 256 * Asc( SubStr( cHead, nPos + 17, 1 ) )
         ELSEIF cType == "V"
            cFault := "The field " + cName + " has a variable length (type V), which cannot be converted."
         ELSEIF cType $ "MBGP" .AND. nLen == 10
            AAdd( aSrc[ SRC_MEMOS ], { cName, nOffset, nField } )
         ELSEIF cType == "M"
            cFault := "The field " + cName + " does not have the length 10."
         ENDIF
         nOffset += nLen
         nPos += 32
      ENDDO
      IF cFault == "" .AND. ! nOffset == aSrc[ SRC_RECORD ]
         cFault := "The length of the fields does not match the length of the record."
      ELSEIF cFault == "" .AND. Len( aSrc[ SRC_MEMOS ] ) == 0
         cFault := "The table has no memo field."
      ENDIF
   ENDCASE
   IF ! cFault == ""
      CloseSource( aSrc )
      Fail( cFault )
   ENDIF

   RETURN aSrc

STATIC PROCEDURE CloseSource( aSrc )

   FClose( aSrc[ SRC_DBF ] )
   FClose( aSrc[ SRC_SMT ] )

   RETURN

STATIC FUNCTION ReadAt( nHandle, nFrom, nLen )

   LOCAL cData := Space( nLen ), nRead

   FSeek( nHandle, nFrom, FS_SET )
   nRead := FRead( nHandle, @cData, nLen )

   RETURN Left( cData, nRead )

/* A whole number without a sign, the low byte first. */
STATIC FUNCTION Number( cData, nFrom, nLen )

   LOCAL n, nValue := 0

   FOR n := nLen - 1 TO 0 STEP -1
      nValue := nValue * 256 + Asc( SubStr( cData, nFrom + n, 1 ) )
   NEXT

   RETURN nValue

/* Calls bDo for each record: ( number, bytes ). */
STATIC PROCEDURE EachRecord( aSrc, bDo )

   LOCAL nRec := 0, cData, n, nLen := aSrc[ SRC_RECORD ], nCount

   DO WHILE nRec < aSrc[ SRC_RECORDS ]
      nCount := Min( CHUNK, aSrc[ SRC_RECORDS ] - nRec )
      cData := ReadAt( aSrc[ SRC_DBF ], aSrc[ SRC_HEADER ] + nRec * nLen, nCount * nLen )
      IF Len( cData ) < nCount * nLen
         Fail( "The whole table cannot be read." )
      ENDIF
      FOR n := 1 TO nCount
         Eval( bDo, nRec + n, SubStr( cData, ( n - 1 ) * nLen + 1, nLen ) )
      NEXT
      nRec += nCount
   ENDDO

   RETURN

/* The size of a block by the memos: the only power of two that puts all of
   them into the file, none over another, the last one at its end. 0 when
   there is no such size or more of them. */
STATIC FUNCTION FindBlock( aSrc )

   LOCAL aLinks := {}, nBlock := 1, nFound := 0
   LOCAL bCollect := {| nRec, cRecord | HB_SYMBOL_UNUSED( nRec ), CollectLinks( aSrc, cRecord, aLinks ) }

   EachRecord( aSrc, bCollect )
   IF Len( aLinks ) == 0
      /* Nothing to read; any size will do. */
      RETURN 64
   ENDIF
   ASort( aLinks,,, {| a, b | a[ 1 ] < b[ 1 ] } )
   DO WHILE nBlock <= 65536
      IF BlockFits( aSrc, aLinks, nBlock )
         IF nFound > 0
            RETURN 0
         ENDIF
         nFound := nBlock
      ENDIF
      nBlock *= 2
   ENDDO

   RETURN nFound

STATIC PROCEDURE CollectLinks( aSrc, cRecord, aLinks )

   LOCAL aMemo, cField, nType, nLen

   FOR EACH aMemo IN aSrc[ SRC_MEMOS ]
      cField := SubStr( cRecord, aMemo[ 2 ] + 1, 10 )
      nType := Number( cField, 1, 2 )
      nLen := Number( cField, 3, 4 )
      IF nType >= 1 .AND. nType <= 6 .AND. nLen > 0
         AAdd( aLinks, { Number( cField, 7, 4 ), nLen, nType } )
      ENDIF
   NEXT

   RETURN

STATIC FUNCTION BlockFits( aSrc, aLinks, nBlock )

   LOCAL aLink, nEnd := 512

   FOR EACH aLink IN aLinks
      IF aLink[ 1 ] * nBlock < nEnd
         RETURN .F.
      ENDIF
      nEnd := aLink[ 1 ] * nBlock + aLink[ 2 ]
   NEXT
   IF nEnd > aSrc[ SRC_SIZE ] .OR. aSrc[ SRC_SIZE ] - nEnd >= nBlock
      RETURN .F.
   ENDIF
   FOR EACH aLink IN aLinks
      IF aLink[ 3 ] != 1 .AND. Asc( ReadAt( aSrc[ SRC_SMT ], aLink[ 1 ] * nBlock, 1 ) ) != aLink[ 3 ]
         RETURN .F.
      ENDIF
   NEXT

   RETURN .T.

/* The value of a memo, NIL for an empty one. cFault (by reference) tells
   why it cannot be read. */
STATIC FUNCTION MemoValue( aSrc, cRecord, aMemo, cFault )

   LOCAL cField := SubStr( cRecord, aMemo[ 2 ] + 1, 10 ), nType, nLen, nFrom, cData, nPos := 1, xValue, lOk := .T.

   cFault := ""
   nType := Number( cField, 1, 2 )
   nLen := Number( cField, 3, 4 )
   nFrom := Number( cField, 7, 4 ) * aSrc[ SRC_BLOCK ]
   IF nType == 0 .OR. nType == 0x2020 .OR. ( nType == 1 .AND. nLen == 0 )
      RETURN NIL
   ENDIF
   IF nType > 6
      cFault := "unknown type " + LTrim( Str( nType ) )
   ELSEIF nFrom < 512 .OR. nLen < 1 .OR. nFrom + nLen > aSrc[ SRC_SIZE ]
      cFault := "the pointer is outside the SMT file"
   ELSE
      cData := ReadAt( aSrc[ SRC_SMT ], nFrom, nLen )
      IF Len( cData ) < nLen
         cFault := "the data cannot be read"
      ELSEIF nType == 1
         RETURN cData
      ELSEIF Asc( cData ) != nType
         cFault := "the data have another type than the pointer"
      ELSE
         xValue := ReadItem( cData, @nPos, @lOk )
         IF ! lOk
            xValue := NIL
            cFault := "damaged data"
         ENDIF
      ENDIF
   ENDIF

   RETURN xValue

/* An item at nPos, which moves behind it. */
STATIC FUNCTION ReadItem( cData, nPos, lOk )

   LOCAL nType := Asc( SubStr( cData, nPos, 1 ) ), nLen, n, xValue, nDec

   IF nPos > Len( cData )
      lOk := .F.
      RETURN NIL
   ENDIF
   nPos++
   SWITCH nType
   CASE 0
      EXIT
   CASE 1
      nLen := Number( cData, nPos, 2 )
      xValue := SubStr( cData, nPos + 2, nLen )
      nPos += 2 + nLen
      EXIT
   CASE 2
      xValue := Bin2L( SubStr( cData, nPos, 4 ) )
      nPos += 4
      EXIT
   CASE 3
      IF nPos + 9 <= Len( cData )
         nDec := Asc( SubStr( cData, nPos + 1, 1 ) )
         xValue := CToF( SubStr( cData, nPos + 2, 8 ) )
         /* The same number that shows its decimals; never a rounded one. */
         IF nDec <= 15 .AND. Round( xValue, nDec ) == xValue
            xValue := Round( xValue, nDec )
         ENDIF
      ENDIF
      nPos += 10
      EXIT
   CASE 4
      n := Bin2L( SubStr( cData, nPos, 4 ) )
      xValue := iif( n > 0, SToD( "19000101" ) + ( n - 2415021 ), SToD( "" ) )
      nPos += 4
      EXIT
   CASE 5
      xValue := Asc( SubStr( cData, nPos, 1 ) ) != 0
      nPos++
      EXIT
   CASE 6
      nLen := Number( cData, nPos, 2 )
      nPos += 2
      /* Every item has a byte at least. */
      IF nPos + nLen - 1 > Len( cData )
         lOk := .F.
         EXIT
      ENDIF
      xValue := Array( nLen )
      FOR n := 1 TO nLen
         xValue[ n ] := ReadItem( cData, @nPos, @lOk )
         IF ! lOk
            EXIT
         ENDIF
      NEXT
      EXIT
   DEFAULT
      lOk := .F.
   END
   lOk := lOk .AND. nPos <= Len( cData ) + 1

   RETURN xValue

/* Reads all memos: what is there and what cannot be read. */
STATIC PROCEDURE CheckMemos( aSrc, hRet )

   LOCAL bCheck := {| nRec, cRecord | CheckRecord( aSrc, hRet, nRec, cRecord ) }

   EachRecord( aSrc, bCheck )

   RETURN

STATIC PROCEDURE CheckRecord( aSrc, hRet, nRec, cRecord )

   LOCAL aMemo, xValue, cFault

   FOR EACH aMemo IN aSrc[ SRC_MEMOS ]
      xValue := MemoValue( aSrc, cRecord, aMemo, @cFault )
      IF ! cFault == ""
         AAdd( hRet[ "bad" ], "record " + LTrim( Str( nRec ) ) + ", field " + aMemo[ 1 ] + ": " + cFault )
      ELSEIF xValue != NIL
         hRet[ "memos" ]++
         IF hb_isArray( xValue )
            hRet[ "arrays" ]++
         ENDIF
      ENDIF
   NEXT

   RETURN

/* ------------------------------------------------------------------ */
/* The new table                                                       */
/* ------------------------------------------------------------------ */

/* The new DBF: the bytes of the old one with empty memo fields, and an
   empty FPT file. */
STATIC PROCEDURE WriteTable( aSrc, cTemp )

   LOCAL nHandle, bWrite, nEnd := aSrc[ SRC_HEADER ] + aSrc[ SRC_RECORDS ] * aSrc[ SRC_RECORD ]

   dbCreate( cTemp + ".dbf", { { "NOTE", "M", 10, 0 } }, "DBFCDX" )
   nHandle := FCreate( cTemp + ".dbf" )
   IF nHandle == F_ERROR
      Fail( "The new table cannot be created." )
   ENDIF
   bWrite := {| nRec, cRecord | HB_SYMBOL_UNUSED( nRec ), Put( nHandle, EmptyMemos( aSrc, cRecord ) ) }
   TRY
      Put( nHandle, Chr( FPT_VERSION ) + SubStr( ReadAt( aSrc[ SRC_DBF ], 0, aSrc[ SRC_HEADER ] ), 2 ) )
      EachRecord( aSrc, bWrite )
      Put( nHandle, ReadAt( aSrc[ SRC_DBF ], nEnd, 1 ) )
   FINALLY
      FClose( nHandle )
   END

   RETURN

STATIC FUNCTION EmptyMemos( aSrc, cRecord )

   LOCAL aMemo

   FOR EACH aMemo IN aSrc[ SRC_MEMOS ]
      cRecord := Stuff( cRecord, aMemo[ 2 ] + 1, 10, Space( 10 ) )
   NEXT

   RETURN cRecord

STATIC PROCEDURE Put( nHandle, cData )

   IF FWrite( nHandle, cData ) != Len( cData )
      Fail( "Cannot write to the disk, it may be full." )
   ENDIF

   RETURN

/* Writes the memos, or compares them with the source when they are there. */
STATIC PROCEDURE WriteMemos( aSrc, cTemp, lCompare )

   LOCAL bDo := {| nRec, cRecord | OneRecord( aSrc, nRec, cRecord, lCompare ) }

   /* The same code page on both sides: the texts go over byte by byte. */
   dbUseArea( .T., "DBFCDX", cTemp + ".dbf", "SMT2FPT", .F., lCompare, hb_SetCodepage() )
   EachRecord( aSrc, bDo )
   dbCloseArea()

   RETURN

STATIC PROCEDURE OneRecord( aSrc, nRec, cRecord, lCompare )

   LOCAL aMemo, xValue, cFault

   dbGoto( nRec )
   FOR EACH aMemo IN aSrc[ SRC_MEMOS ]
      xValue := MemoValue( aSrc, cRecord, aMemo, @cFault )
      IF lCompare
         IF ! Same( iif( xValue == NIL, "", xValue ), FieldGet( aMemo[ 3 ] ) )
            Fail( "The check does not match: record " + LTrim( Str( nRec ) ) + ", field " + aMemo[ 1 ] + "." )
         ENDIF
      ELSEIF xValue != NIL
         FieldPut( aMemo[ 3 ], xValue )
      ENDIF
   NEXT

   RETURN

STATIC FUNCTION Same( xOne, xTwo )

   LOCAL n

   IF hb_isArray( xOne )
      IF ! hb_isArray( xTwo ) .OR. Len( xOne ) != Len( xTwo )
         RETURN .F.
      ENDIF
      FOR n := 1 TO Len( xOne )
         IF ! Same( xOne[ n ], xTwo[ n ] )
            RETURN .F.
         ENDIF
      NEXT
      RETURN .T.
   ELSEIF hb_isString( xOne )
      RETURN hb_isString( xTwo ) .AND. xOne == xTwo
   ENDIF

   RETURN ValType( xOne ) == ValType( xTwo ) .AND. xOne == xTwo

STATIC PROCEDURE CloseTemp()

   IF Select( "SMT2FPT" ) > 0
      SMT2FPT->( dbCloseArea() )
   ENDIF

   RETURN

/* The header as it was, with the date of the last change. */
STATIC PROCEDURE WriteHead( aSrc, cFile )

   LOCAL nHandle := FOpen( cFile, FO_READWRITE )

   IF nHandle == F_ERROR
      Fail( "The new table cannot be finished." )
   ENDIF
   Put( nHandle, Chr( FPT_VERSION ) + SubStr( ReadAt( aSrc[ SRC_DBF ], 0, 32 ), 2 ) )
   FClose( nHandle )

   RETURN

/* The old files go to the folder of the originals, the new ones take their
   names. A failure puts everything back. Returns the folder. */
STATIC FUNCTION Exchange( cPath, cName, cFile, cSmt, cTemp )

   LOCAL cFolder := cPath + BACKUP_FOLDER, aMoves := {}, n, cOld, cTo, cFault := ""

   IF ! hb_DirExists( cFolder ) .AND. hb_DirCreate( cFolder ) != 0
      cFault := "The folder " + cFolder + " cannot be created."
   ENDIF
   cFolder += hb_osPathSeparator()
   cOld := FindFile( cPath, cName + ".fpt" )
   FOR EACH cTo IN { cFile, cSmt, cOld }
      IF ! cTo == ""
         AAdd( aMoves, { cTo, cFolder + SubStr( cTo, Len( cPath ) + 1 ) } )
      ENDIF
   NEXT
   AAdd( aMoves, { cTemp + ".dbf", cFile } )
   AAdd( aMoves, { cTemp + ".fpt", cPath + cName + ".fpt" } )
   FOR n := 1 TO Len( aMoves )
      IF cFault == "" .AND. n <= Len( aMoves ) - 2 .AND. File( aMoves[ n, 2 ] )
         cFault := "The original file already is in the backup: " + aMoves[ n, 2 ]
      ENDIF
   NEXT
   n := 0
   DO WHILE cFault == "" .AND. n < Len( aMoves )
      n++
      IF FRename( aMoves[ n, 1 ], aMoves[ n, 2 ] ) != 0
         cFault := "The file cannot be renamed: " + aMoves[ n, 1 ]
         n--
      ENDIF
   ENDDO
   IF ! cFault == ""
      DO WHILE n > 0
         FRename( aMoves[ n, 2 ], aMoves[ n, 1 ] )
         n--
      ENDDO
      FErase( cTemp + ".dbf" )
      FErase( cTemp + ".fpt" )
      Fail( cFault )
   ENDIF

   RETURN cFolder

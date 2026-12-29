/*
 * sixmore.prg – less used functions of SIx Driver (Sx_*, rdd_*) of the
 * rHarbour library: settings of drivers, semaphores, packed dates, blobs
 * and sections of .ini files.
 *
 * Written for rHarbour; the functions behave as those of xHarbour
 * (source/rdd/hbsix/sxcompat.prg, sxsem.c, sxdate.c, sxfname.c, sxutil.c,
 * sxini.prg, sxtrig.prg). Orders, locks and encryption are in hbsix.prg.
 */
/*
 * SPDX-License-Identifier: GPL-2.0-or-later
 *
 * Parts of this file come from Harbour (src/rdd/hbsix/sxcompat.prg,
 * sxini.prg, sxtrig.prg) and were changed for rHarbour in 2026:
 *
 * Copyright 2007 Przemyslaw Czerpak <druzus / at / priv.onet.pl>
 *
 * They keep the license of Harbour: the GNU GPL version 2 or any later
 * version, with the special exception of the Harbour Project. See the
 * files LICENSE, LICENSE-EXCEPTION and NOTICE.md.
 */

#include "common.ch"
#include "dbinfo.ch"
#include "fileio.ch"
#include "hbsxdef.ch"
#include "set.ch"

#define SEM_TRIES      25
#define INI_SECTION    "SXKEYWORDS"

MEMVAR SxIniInfo

/* ---- settings of the drivers ------------------------------------------ */

FUNCTION rdd_Count()
   RETURN Len( rddList() )

FUNCTION rdd_Name( nDriver )

   LOCAL aDrivers := rddList()

   IF HB_ISNUMERIC( nDriver ) .AND. nDriver >= 1 .AND. nDriver <= Len( aDrivers )
      RETURN aDrivers[ nDriver ]
   ENDIF

   RETURN ""

/* rdd_Info( [cDriver|nArea] ): { cDriver, .T., table, bag, order and memo
   extension }, {} for an unknown driver. */
FUNCTION rdd_Info( xDriver )

   LOCAL cDriver

   DO CASE
   CASE xDriver == NIL
      cDriver := rddSetDefault()
   CASE HB_ISNUMERIC( xDriver )
      IF ! Empty( Alias( xDriver ) )
         cDriver := ( xDriver )->( rddName() )
      ENDIF
   CASE HB_ISSTRING( xDriver )
      xDriver := Upper( AllTrim( xDriver ) )
      IF AScan( rddList(), {| c | Upper( c ) == xDriver } ) > 0
         cDriver := xDriver
      ENDIF
   ENDCASE
   IF Empty( cDriver )
      RETURN {}
   ENDIF

   RETURN { cDriver, .T., rddInfo( RDDI_TABLEEXT,, cDriver ), rddInfo( RDDI_ORDBAGEXT,, cDriver ), ;
      rddInfo( RDDI_ORDEREXT,, cDriver ), rddInfo( RDDI_MEMOEXT,, cDriver ) }

FUNCTION Sx_IsDBT( cRdd )
   RETURN rddInfo( RDDI_MEMOTYPE,, cRdd ) == DB_MEMO_DBT

FUNCTION Sx_MemoExt( cNew, cRdd )
   RETURN rddInfo( RDDI_MEMOEXT, cNew, cRdd )

FUNCTION Sx_MemoBlk( nNew, cRdd )
   RETURN rddInfo( RDDI_MEMOBLOCKSIZE, nNew, cRdd )

FUNCTION Sx_SetMemoBlock( nNew, cRdd )
   RETURN rddInfo( RDDI_MEMOBLOCKSIZE, nNew, cRdd )

FUNCTION Sx_StrXCheck( lNew, cRdd )
   RETURN rddInfo( RDDI_STRICTSTRUCT, lNew, cRdd )

FUNCTION Sx_LockRetry( nNew, cRdd )
   RETURN rddInfo( RDDI_LOCKRETRY, nNew, cRdd )

FUNCTION Sx_AutoOpen( lNew, cRdd )
   RETURN rddInfo( RDDI_AUTOOPEN, lNew, cRdd )

FUNCTION Sx_AutoShare( lNew, cRdd )
   RETURN rddInfo( RDDI_AUTOSHARE, lNew, cRdd )

/* Reading indexes without locks ("turbo") for one table and for a driver;
   an explicit NIL returns an area to the setting of its driver. */
FUNCTION Sx_TurboArea( lNew )

   IF ! Used()
      RETURN .F.
   ENDIF

   RETURN dbInfo( DBI_DIRTYREAD, iif( PCount() > 0 .AND. lNew == NIL, 0, lNew ) )

FUNCTION Sx_SetTurbo( lNew, cRdd )
   RETURN rddInfo( RDDI_DIRTYREAD, iif( PCount() > 0 .AND. lNew == NIL, 0, lNew ), cRdd )

/* ---- tables --------------------------------------------------------------- */

/* 0 without a table, 1 plain, 2 encrypted: the table and the record. */
FUNCTION Sx_TableType()
   RETURN iif( ! Used(), 0, iif( dbInfo( DBI_ISENCRYPTED ), 2, 1 ) )

FUNCTION Sx_IDType()
   RETURN iif( ! Used(), 0, iif( dbRecordInfo( DBRI_ENCRYPTED ), 2, 1 ) )

FUNCTION Sx_Blob2File( cFile, cField )
   RETURN dbFileGet( cField, cFile, FILEGET_OVERWRITE )

/* xHarbour calls dbFileGet() here by mistake and overwrites the file. */
FUNCTION Sx_File2Blob( cFile, cField, nAction )
   RETURN dbFilePut( cField, cFile, iif( HB_ISNUMERIC( nAction ), nAction, 0 ) )

/* dbCreate() with the field types of SIx Driver: V fields have six bytes
   more, dates of 3 and integers of 4 bytes are V fields too. */
FUNCTION Sx_dbCreate( cFile, aStruct, cRdd )

   LOCAL aField, aNew := AClone( aStruct )

   FOR EACH aField IN aNew
      DO CASE
      CASE aField[ 2 ] == "V"
         aField[ 3 ] += 6
      CASE aField[ 2 ] == "D" .AND. aField[ 3 ] == 3
         aField[ 2 ] := "V"
      CASE aField[ 2 ] == "I" .AND. aField[ 3 ] == 4
         aField[ 2 ] := "V"
      ENDCASE
   NEXT

   RETURN dbCreate( cFile, aNew, cRdd )

/* Length of a field, of a V field without its six internal bytes. */
FUNCTION Sx_VSigLen( xField )

   LOCAL nField := 0, nLen

   IF ! Used()
      RETURN 0
   ENDIF
   DO CASE
   CASE HB_ISSTRING( xField )
      nField := FieldPos( xField )
   CASE HB_ISNUMERIC( xField )
      nField := xField
   ENDCASE
   IF nField < 1 .OR. nField > FCount()
      RETURN 0
   ENDIF
   nLen := FieldLen( nField )

   RETURN iif( FieldType( nField ) == "V" .AND. nLen >= 6, nLen - 6, nLen )

FUNCTION Sx_VFGet( cExpr, nLen )
   RETURN iif( Used() .AND. PCount() == 2, PadR( &cExpr, nLen ), NIL )

FUNCTION Sx_ClearOrder( xOrder )
   RETURN ordBagClear( xOrder )

/* The shared lock Sx_ROXLock() sets on an index. */
FUNCTION Sx_IsMyROX( xTag, xBag )
   RETURN SxOrdFlag( DBOI_READLOCK, xTag, xBag, NIL, .F. )

/* Whether the order can be locked for reading: indexes of rHarbour are
   locked for each operation, so any order can. */
FUNCTION Sx_IsROXLock( xTag, xBag )
   RETURN Used() .AND. OrdNumber( iif( xTag == NIL, OrdSetFocus(), xTag ), xBag ) > 0

/* Sx_SortOption( [lUseCurrent] ): new orders go through the current one. */
FUNCTION Sx_SortOption( lNew )
   RETURN SxOrdFlag( DBOI_USECURRENT, NIL, NIL, iif( HB_ISLOGICAL( lNew ), lNew, NIL ), ! ( Used() .AND. RddName() == "DBFNTX" ) )

STATIC FUNCTION SxOrdFlag( nInfo, xTag, xBag, xNew, lDefault )

   LOCAL xResult

   IF Used()
      xResult := dbOrderInfo( nInfo, iif( HB_ISSTRING( xBag ), xBag, NIL ), ;
         iif( xTag != NIL .AND. ValType( xTag ) $ "CN", xTag, NIL ), xNew )
      IF HB_ISLOGICAL( xResult )
         RETURN xResult
      ENDIF
   ENDIF

   RETURN lDefault

/* The trigger SIx Driver installs itself: it removes itself at once. */
FUNCTION Sx_DefTrigger( nEvent )

   IF nEvent == EVENT_PREUSE
      Sx_SetTrigger( TRIGGER_REMOVE )
   ENDIF

   RETURN .T.

/* ---- semaphores -------------------------------------------------------------- */

/* The file of semaphore xName, by default named after the order; "" when
   there is no name. */
STATIC FUNCTION SemFile( xName )

   LOCAL cName, cDir, cExt

   IF HB_ISSTRING( xName ) .AND. ! xName == ""
      cName := xName
   ELSEIF Used()
      cName := dbOrderInfo( DBOI_NAME,, iif( HB_ISNUMERIC( xName ) .AND. Int( xName ) != 0, xName, NIL ) )
   ENDIF
   IF Empty( cName )
      RETURN ""
   ENDIF
   cName := Lower( cName )
   hb_FNameSplit( cName, @cDir,, @cExt )

   RETURN iif( Empty( cDir ), Set( _SET_DEFAULT ), "" ) + cName + iif( Empty( cExt ), ".sem", "" )

/* Opens the file for this process alone, waiting while others have it.
   lNew by reference allows to create it. */
STATIC FUNCTION SemOpen( cFile, lCreate, lNew )

   LOCAL nHandle, nTry, nError

   lNew := .F.
   FOR nTry := 1 TO SEM_TRIES
      nHandle := FOpen( cFile, FO_READWRITE + FO_EXCLUSIVE )
      IF nHandle != F_ERROR
         EXIT
      ENDIF
      nError := FError()
      IF lCreate
         nHandle := hb_FCreate( cFile, FC_NORMAL, FO_EXCL + FO_EXCLUSIVE )
         IF nHandle != F_ERROR
            lNew := .T.
            EXIT
         ENDIF
      ELSEIF nError != 5 .AND. nError != 32 .AND. nError != 33
         EXIT
      ENDIF
      hb_idleSleep( 0.01 )
   NEXT

   RETURN nHandle

STATIC FUNCTION SemWrite( nHandle, nUsers )

   FSeek( nHandle, 0, FS_SET )

   RETURN FWrite( nHandle, W2Bin( nUsers ) ) == 2

/* Sx_MakeSem( [cName] ): one user more; their number, -1 on an error. */
FUNCTION Sx_MakeSem( xName )

   LOCAL cFile := SemFile( xName ), nHandle, lNew, nUsers := -1, cCount := Space( 2 )

   IF cFile == ""
      RETURN -1
   ENDIF
   nHandle := SemOpen( cFile, .T., @lNew )
   IF nHandle != F_ERROR
      IF lNew
         nUsers := 1
      ELSEIF FRead( nHandle, @cCount, 2 ) == 2
         nUsers := Bin2I( cCount ) + 1
      ENDIF
      IF nUsers != -1 .AND. ! SemWrite( nHandle, nUsers )
         nUsers := -1
      ENDIF
      FClose( nHandle )
   ENDIF

   RETURN nUsers

/* Sx_KillSem( [cName] ): one user less; the last one deletes the file. */
FUNCTION Sx_KillSem( xName )

   LOCAL cFile := SemFile( xName ), nHandle, lNew, nUsers := -1, cCount := Space( 2 )

   IF cFile == ""
      RETURN -1
   ENDIF
   nHandle := SemOpen( cFile, .F., @lNew )
   IF nHandle != F_ERROR
      IF FRead( nHandle, @cCount, 2 ) == 2
         nUsers := Bin2I( cCount ) - 1
         SemWrite( nHandle, nUsers )
      ENDIF
      FClose( nHandle )
      IF nUsers == 0
         FErase( cFile )
      ENDIF
   ENDIF

   RETURN nUsers

FUNCTION Sx_IsSem( xName )

   LOCAL cFile := SemFile( xName ), nHandle, lNew

   IF cFile == ""
      RETURN .F.
   ENDIF
   nHandle := SemOpen( cFile, .F., @lNew )
   IF nHandle != F_ERROR
      FClose( nHandle )
   ENDIF

   RETURN nHandle != F_ERROR

/* ---- texts and dates --------------------------------------------------------- */

/* A date in three bytes that sort as the dates do, and back. */
FUNCTION Sx_DToP( dDate )

   LOCAL nPacked

   IF ! HB_ISDATE( dDate )
      dDate := SToD( "" )
   ENDIF
   nPacked := ( Year( dDate ) * 16 + Month( dDate ) ) * 32 + Day( dDate )

   RETURN Chr( hb_bitAnd( Int( nPacked / 65536 ), 255 ) ) + ;
      Chr( hb_bitAnd( Int( nPacked / 256 ), 255 ) ) + Chr( nPacked % 256 )

FUNCTION Sx_PToD( cPacked )

   LOCAL nPacked

   IF ! HB_ISSTRING( cPacked ) .OR. Len( cPacked ) < 3
      RETURN SToD( "" )
   ENDIF
   nPacked := ( Asc( cPacked ) * 256 + Asc( SubStr( cPacked, 2, 1 ) ) ) * 256 + ;
      Asc( SubStr( cPacked, 3, 1 ) )

   RETURN SToD( StrZero( Int( nPacked / 512 ), 4 ) + ;
      StrZero( Int( nPacked / 32 ) % 16, 2 ) + StrZero( nPacked % 32, 2 ) )

/* The name of a file without its path and extension; lPath and lExt keep
   them. */
FUNCTION Sx_FNameParser( cFile, lPath, lExt )

   LOCAL cDir, cName, cExt

   IF ! HB_ISSTRING( cFile )
      RETURN ""
   ENDIF
   hb_FNameSplit( cFile, @cDir, @cName, @cExt )

   RETURN iif( HB_ISLOGICAL( lPath ) .AND. lPath, cDir, "" ) + AllTrim( cName ) + ;
      iif( HB_ISLOGICAL( lExt ) .AND. lExt, AllTrim( cExt ), "" )

/* An expression without repeated spaces and in upper case, except for the
   text in quotation marks. */
FUNCTION Sx_SlimFast( cExpr )

   LOCAL cResult := "", cChar, cQuote := "", nLen

   IF ! HB_ISSTRING( cExpr )
      RETURN ""
   ENDIF
   FOR EACH cChar IN cExpr
      DO CASE
      CASE cChar == cQuote
         cQuote := ""
      CASE cChar == '"' .OR. cChar == "'"
         cQuote := cChar
      CASE cQuote == ""
         nLen := Len( cResult )
         IF cChar == " " .AND. nLen > 0 .AND. Right( cResult, 1 ) == " "
            LOOP
         ENDIF
         cChar := Upper( cChar )
      ENDCASE
      cResult += cChar
   NEXT

   RETURN cResult

FUNCTION Sx_WildMatch( cPattern, cValue )
   RETURN HB_ISSTRING( cPattern ) .AND. ! cPattern == "" .AND. HB_ISSTRING( cValue ) .AND. ;
      hb_WildMatch( cPattern, cValue )

/* No error of SIx Driver is ever pending. */
FUNCTION Sx_Error()
   RETURN 0

/* ---- .ini files ----------------------------------------------------------------- */

/*
 * _sx_IniInit( nArea ) reads the .ini file next to the table of an area;
 * section SXKEYWORDS may name its trigger. The sections stay in the public
 * variable SxIniInfo for Sx_IniHeader().
 */
FUNCTION _sx_IniInit( nArea )

   LOCAL cDir, cName, hIni, hSection, xKey, cFile, hTexts

   IF Type( "SxIniInfo" ) == "U"
      PUBLIC SxIniInfo := hb_Hash()
   ENDIF
   IF nArea == NIL
      RETURN .F.
   ENDIF
   cFile := ( nArea )->( dbInfo( DBI_FULLPATH ) )
   hb_FNameSplit( cFile, @cDir, @cName )
   cFile := cDir + cName + ".ini"
   hIni := iif( File( cFile ), hb_ReadIni( cFile, .F.,, .F. ), NIL )
   IF Empty( hIni )
      RETURN .F.
   ENDIF
   IF hb_HHasKey( hIni, INI_SECTION ) .AND. hb_HHasKey( hIni[ INI_SECTION ], "TRIGGER" )
      ( nArea )->( Sx_SetTrigger( TRIGGER_INSTALL, hIni[ INI_SECTION ][ "TRIGGER" ] ) )
   ENDIF
   hTexts := hb_Hash()
   FOR EACH xKey IN hb_HKeys( hIni )
      hSection := hIni[ xKey ]
      IF HB_ISHASH( hSection )
         hTexts[ xKey ] := {}
         AEval( hb_HKeys( hSection ), {| c | AAdd( hTexts[ xKey ], { c, hSection[ c ] } ) } )
      ELSE
         hTexts[ xKey ] := hSection
      ENDIF
   NEXT
   SxIniInfo[ nArea ] := hTexts

   RETURN .F.

/* xHarbour's version never finds the table it should change, so options of
   opening in the .ini file have no effect. */
PROCEDURE _sxOpenInit()
   RETURN

/* The { cName, cValue } pairs of a section of the .ini file of a table. */
FUNCTION Sx_IniHeader( cSection, nArea )

   IF nArea == NIL
      nArea := Select()
   ENDIF
   IF ! Type( "SxIniInfo" ) == "U" .AND. hb_HHasKey( SxIniInfo, nArea ) .AND. ;
         hb_HHasKey( SxIniInfo[ nArea ], Upper( cSection ) )
      RETURN SxIniInfo[ nArea ][ Upper( cSection ) ]
   ENDIF

   RETURN {}

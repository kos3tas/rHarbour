// Tables as objects (HBTable, HBOrder, HBRecord, HBField) and the network
// functions Net*() of xHarbour; the commands are in ttable.ch.
/*
 * SPDX-License-Identifier: GPL-2.0-or-later
 *
 * Parts of this file come from xHarbour (source/rtl/ttable.prg) and were
 * changed for rHarbour in 2026:
 *
 * Copyright 2000-2003 Manos Aspradakis maspr@otenet.gr
 * Copyright 2000-2002 Luiz Rafael Culik
 *
 * They keep the license of xHarbour: the GNU GPL version 2 or any later
 * version, with the special exception of the Harbour Project. See the
 * files LICENSE, LICENSE-EXCEPTION and NOTICE.md.
 */

#include "common.ch"
#include "dbinfo.ch"
#include "error.ch"
#include "hbclass.ch"
#include "inkey.ch"
#include "ord.ch"
#include "set.ch"
#include "ttable.ch"

STATIC s_nNetDelay := 30
STATIC s_lNetOk := .F.
STATIC s_cNetColor := "GR+/R"
STATIC s_aTables := {}

// ----- network -------------------------------------------------------------

STATIC FUNCTION SaveLine()

   RETURN SaveScreen( MaxRow(), 0, MaxRow(), MaxCol() )

STATIC PROCEDURE RestoreLine( cSaved )

   RestScreen( MaxRow(), 0, MaxRow(), MaxCol(), cSaved )

   RETURN

STATIC PROCEDURE ShowRetry( cText )

   DispOutAt( MaxRow(), 0, PadC( cText, MaxCol() + 1 ), s_cNetColor )

   RETURN

// Opens a table, trying again for nSeconds (0 is for ever) or until Esc.
FUNCTION NetDbUse( cDatabase, cAlias, nSeconds, cDriver, lNew, lShared, lReadOnly )

   LOCAL cSaved := SaveLine()
   LOCAL lForever

   DEFAULT cDriver TO "DBFCDX"
   DEFAULT lNew TO .T.
   DEFAULT lShared TO NET_OPEN_MODE
   DEFAULT lReadOnly TO .F.
   DEFAULT nSeconds TO s_nNetDelay

   s_lNetOk := .F.
   lForever := nSeconds == 0
   DO WHILE lForever .OR. nSeconds > 0
      dbUseArea( lNew, cDriver, cDatabase, cAlias, lShared, lReadOnly )
      IF ! NetErr()
         s_lNetOk := .T.
         EXIT
      ENDIF
      ShowRetry( "Network retry | " + LTrim( Str( nSeconds, 6, 1 ) ) + " | ESCape = Exit " )
      IF Inkey( 0.5 ) == K_ESC
         EXIT
      ENDIF
      nSeconds -= 0.5
   ENDDO
   RestoreLine( cSaved )

   RETURN s_lNetOk

// NetLock( nType, lReleaseLocks, nSeconds ): locks the record or the file
// or appends a record; asks when the time has run out.
FUNCTION NetLock( nType, lReleaseLocks, nSeconds )

   LOCAL aNames := { "Record Lock", "File Lock", "File Append" }
   LOCAL cSaved, bTry, xWhat, nLeft

   IF ! HB_ISNUMERIC( nType ) .OR. AScan( { NET_RECLOCK, NET_FILELOCK, NET_APPEND }, nType ) == 0
      Alert( "Invalid Argument passed to NETLOCK()" )
      RETURN .F.
   ENDIF
   DEFAULT lReleaseLocks TO .F.
   DEFAULT nSeconds TO s_nNetDelay

   SWITCH nType
   CASE NET_RECLOCK
      xWhat := iif( lReleaseLocks, NIL, RecNo() )
      bTry := {| x | dbRLock( x ) }
      EXIT
   CASE NET_FILELOCK
      bTry := {|| FLock() }
      EXIT
   CASE NET_APPEND
      xWhat := lReleaseLocks
      bTry := {| x | dbAppend( x ), ! NetErr() }
      EXIT
   END

   cSaved := SaveLine()
   s_lNetOk := .F.
   nLeft := nSeconds
   DO WHILE ! ( s_lNetOk := Eval( bTry, xWhat ) )
      IF nLeft > 0
         ShowRetry( "Network Retry ( " + dbInfo( DBI_ALIAS ) + " - " + aNames[ nType ] + " ) | " + ;
            Str( nLeft, 3 ) + " | ESC Exit" )
         IF Inkey( 1 ) == K_ESC
            EXIT
         ENDIF
         nLeft--
      ELSEIF Alert( RETRY_MSG, { "  YES  ", "  NO  " } ) == 1
         nLeft := nSeconds
      ELSE
         EXIT
      ENDIF
   ENDDO
   RestoreLine( cSaved )

   RETURN s_lNetOk

// Evaluates the block until it returns .T. or the time runs out.
FUNCTION NetFunc( bBlock, nSeconds )

   LOCAL lForever

   DEFAULT nSeconds TO s_nNetDelay
   lForever := nSeconds == 0
   DO WHILE lForever .OR. nSeconds > 0
      IF Eval( bBlock )
         RETURN .T.
      ENDIF
      Inkey( 0.5 )
      nSeconds -= 0.5
   ENDDO

   RETURN .F.

// Opens tables given as { cFile, cAlias, [aIndexes] }; 0 when all is
// open, -1 no such table, -2 it did not open, -3 no such index.
FUNCTION NetOpenFiles( aFiles )

   LOCAL aFile, cIndex

   FOR EACH aFile IN aFiles
      IF ! File( aFile[ 1 ] )
         RETURN -1
      ENDIF
      IF ! NetDbUse( aFile[ 1 ], aFile[ 2 ], s_nNetDelay, "DBFCDX" )
         RETURN -2
      ENDIF
      IF Len( aFile ) > 2 .AND. HB_ISARRAY( aFile[ 3 ] )
         FOR EACH cIndex IN aFile[ 3 ]
            IF ! File( cIndex )
               RETURN -3
            ENDIF
            ordListAdd( cIndex )
         NEXT
      ENDIF
   NEXT

   RETURN 0

FUNCTION NetDelete()

   RETURN ChangeRecord( {|| dbDelete() }, "DELETE" )

FUNCTION NetRecall()

   RETURN ChangeRecord( {|| dbRecall() }, "RECALL" )

STATIC FUNCTION ChangeRecord( bChange, cWhat )

   LOCAL lDone := NetLock( NET_RECLOCK )

   IF lDone
      Eval( bChange )
      dbSkip( 0 )
      dbCommit()
   ELSE
      Alert( " Failed to " + cWhat + " Record -> " + Str( RecNo() ) )
   ENDIF

   RETURN lDone

FUNCTION NetRecLock( nSeconds )

   RETURN NetLock( NET_RECLOCK, NIL, nSeconds )

FUNCTION NetFileLock( nSeconds )

   RETURN NetLock( NET_FILELOCK, NIL, nSeconds )

FUNCTION NetAppend( nSeconds, lReleaseLocks )

   LOCAL xOrder := ordSetFocus( 0 )
   LOCAL lDone := NetLock( NET_APPEND, lReleaseLocks, nSeconds )

   ordSetFocus( xOrder )

   RETURN lDone

PROCEDURE NetFlush()

   dbCommitAll()
   dbUnlockAll()
   dbSkip( 0 )

   RETURN

FUNCTION NetCommitAll()

   LOCAL nArea

   FOR nArea := 1 TO MAX_TABLE_AREAS
      IF ! Empty( Alias( nArea ) )
         ( nArea )->( dbCommit() )
         ( nArea )->( dbUnlock() )
      ENDIF
   NEXT

   RETURN nArea

FUNCTION IsLocked( nRecord )

   DEFAULT nRecord TO RecNo()

   RETURN AScan( dbRLockList(), {| n | n == nRecord } ) > 0

FUNCTION NetError()

   RETURN ! s_lNetOk

FUNCTION SetNetDelay( nSeconds )

   LOCAL nOld := s_nNetDelay

   IF nSeconds != NIL
      s_nNetDelay := nSeconds
   ENDIF

   RETURN nOld

FUNCTION SetNetMsgColor( cColor )

   LOCAL cOld := s_cNetColor

   IF cColor != NIL
      s_cNetColor := cColor
   ENDIF

   RETURN cOld

// ----- list of tables ------------------------------------------------------

// Opens a table as an object with its fields as variables; an alias that
// is open already gives the same object.
FUNCTION TableNew( cDBF, cAlias, cOrderBag, cDriver, lNet, cPath, lNew, lReadOnly )

   LOCAL lAutoOpen, oTable, oResult, nAt

   DEFAULT lNet TO .T.
   DEFAULT cAlias TO WithoutExt( cDBF )

   nAt := AScan( s_aTables, {| aRow | aRow[ 1 ] == Upper( cAlias ) } )
   IF nAt > 0
      IF s_aTables[ nAt, 2 ]:Used()
         RETURN s_aTables[ nAt, 2 ]
      ENDIF
      ADel( s_aTables, nAt, .T. )
   ENDIF

   lAutoOpen := Set( _SET_AUTOPEN, .F. )
   oTable := HBTable():New( cDBF, cAlias, cOrderBag, cDriver, lNet, cPath, lNew, lReadOnly )
   IF oTable:Open()
      oResult := oTable:FldInit()
      AAdd( s_aTables, { Upper( cAlias ), oResult } )
   ENDIF
   Set( _SET_AUTOPEN, lAutoOpen )

   RETURN oResult

FUNCTION GetTable( cAlias )

   LOCAL nAt := AScan( s_aTables, {| aRow | aRow[ 1 ] == Upper( cAlias ) } )

   RETURN iif( nAt > 0, s_aTables[ nAt, 2 ], NIL )

STATIC FUNCTION WithoutExt( cFile )

   LOCAL nDot := RAt( ".", cFile )

   RETURN iif( nDot > Max( RAt( "/", cFile ), RAt( "\", cFile ) ), Left( cFile, nDot - 1 ), cFile )

STATIC FUNCTION CompileText( cText )

   RETURN &( "{||" + cText + "}" )

// ----- fields and records --------------------------------------------------

CLASS HBField

   DATA Alias INIT Alias()
   DATA Name  INIT ""
   DATA Type  INIT "C"
   DATA Len   INIT 0
   DATA Dec   INIT 0
   DATA Order INIT 0
   DATA Value

   METHOD Get() INLINE ::Value := ( ::Alias )->( FieldGet( ::Order ) )
   METHOD Put( x ) INLINE ::Value := x, ( ::Alias )->( FieldPut( ::Order, x ) )

ENDCLASS

CLASS HBRecord

   DATA Buffer  INIT {}
   DATA Alias   INIT Alias()
   DATA Number  INIT 0
   DATA aFields INIT {}

   METHOD New( cAlias )
   METHOD Get()
   METHOD Put()

ENDCLASS

METHOD New( cAlias ) CLASS HBRecord

   LOCAL aStruct, aField, oField

   DEFAULT cAlias TO Alias()
   ::Alias := cAlias
   aStruct := ( cAlias )->( dbStruct() )
   ::aFields := {}
   FOR EACH aField IN aStruct
      oField := HBField():New()
      oField:Alias := cAlias
      oField:Order := HB_EnumIndex()
      oField:Name := aField[ 1 ]
      oField:Type := aField[ 2 ]
      oField:Len := aField[ 3 ]
      oField:Dec := aField[ 4 ]
      AAdd( ::aFields, oField )
   NEXT
   ::Buffer := Array( Len( ::aFields ) )

   RETURN Self

METHOD Get() CLASS HBRecord

   LOCAL nField

   FOR nField := 1 TO Len( ::aFields )
      ::Buffer[ nField ] := ::aFields[ nField ]:Get()
   NEXT
   ::Number := ( ::Alias )->( RecNo() )

   RETURN NIL

// Writes the fields that differ from what Get() has read.
METHOD Put() CLASS HBRecord

   LOCAL nField

   FOR nField := 1 TO Len( ::aFields )
      IF ! ::aFields[ nField ]:Value == ::Buffer[ nField ]
         ::aFields[ nField ]:Put( ::Buffer[ nField ] )
      ENDIF
   NEXT

   RETURN NIL

// ----- table ---------------------------------------------------------------

CLASS HBTable

   DATA Buffer        INIT {}
   DATA Alias         INIT Alias()
   DATA Area          INIT 0
   DATA oRec
   DATA aStruc        INIT {}
   DATA nRecno        INIT 0
   DATA cDBF          INIT ""
   DATA cOrderBag     INIT ""
   DATA cOrderFile    INIT ""
   DATA cPath         INIT ""
   DATA Driver        INIT "DBFCDX"
   DATA IsNew         INIT .T.
   DATA IsReadOnly    INIT .F.
   DATA IsNet         INIT .T.
   DATA aSaveState    INIT {}
   DATA lMonitor      INIT .F.
   DATA ReadBuffers   INIT {}
   DATA WriteBuffers  INIT {}
   DATA DeleteBuffers INIT {}
   DATA nDataOffset   INIT 0
   DATA BlankBuffer   INIT {}
   DATA aOrders       INIT {}
   DATA aChildren     INIT {}
   DATA oParent

   METHOD New( cDBF, cAlias, cOrderBag, cDriver, lNet, cPath, lNew, lReadOnly )
   METHOD Open()
   METHOD FldInit()
   METHOD Kill() INLINE ( ::Alias )->( dbCommit() ), ( ::Alias )->( dbUnlock() ), ;
      ( ::Alias )->( dbCloseArea() ), ::ClearBuffers()
   METHOD Used() INLINE Select( ::Alias ) > 0
   METHOD SetFocus() INLINE dbSelectArea( ::Alias ), Select()

   METHOD Eof() INLINE ( ::Alias )->( Eof() )
   METHOD Bof() INLINE ( ::Alias )->( Bof() )
   METHOD Found() INLINE ( ::Alias )->( Found() )
   METHOD RecNo() INLINE ( ::Alias )->( RecNo() )
   METHOD LastRec() INLINE ( ::Alias )->( LastRec() )
   METHOD Skip( n ) INLINE ( ::Alias )->( dbSkip( n ) ), ::nRecno := ::RecNo()
   METHOD dbSkip( n ) INLINE ( ::Alias )->( dbSkip( n ) ), ::nRecno := ::RecNo()
   METHOD Goto( n ) INLINE ( ::Alias )->( dbGoto( n ) )
   METHOD dbGoto( n ) INLINE ( ::Alias )->( dbGoto( n ) )
   METHOD GoTop() INLINE ( ::Alias )->( dbGoTop() )
   METHOD GoBottom() INLINE ( ::Alias )->( dbGoBottom() )
   METHOD dbMove( nWhere )
   METHOD dbSeek( xKey, lSoft, lLast ) INLINE ( ::Alias )->( dbSeek( xKey, lSoft, lLast ) )
   METHOD Locate( bFor, bWhile, nNext, nRec, lRest ) INLINE ;
      ( ::Alias )->( __dbLocate( bFor, bWhile, nNext, nRec, lRest ) )
   METHOD Continue() INLINE ( ::Alias )->( __dbContinue() )
   METHOD dbEval( bDo, bFor, bWhile, nNext, nRec, lRest ) INLINE ;
      ( ::Alias )->( dbEval( bDo, bFor, bWhile, nNext, nRec, lRest ) )

   METHOD Append( xSeconds ) INLINE iif( ::IsNet, ( ::Alias )->( NetAppend( xSeconds ) ), ;
      ( ::Alias )->( dbAppend() ) )
   METHOD Recall() INLINE ( ::Alias )->( NetRecall() )
   METHOD Delete( lKeep )
   METHOD Read( lKeep )
   METHOD ReadBlank( lKeep )
   METHOD Write( lKeep )
   METHOD BufWrite( aBuffer )
   METHOD ClearBuffers() INLINE ::ReadBuffers := {}, ::WriteBuffers := {}, ::DeleteBuffers := {}
   METHOD SetMonitor( lOn )
   METHOD Undo( nBuffer, nLevel )

   METHOD dbFilter() INLINE ( ::Alias )->( dbFilter() )
   METHOD SetFilter( cFilter )
   METHOD AddChild( oChild, cKey )

   METHOD dbInfo( n, x ) INLINE ( ::Alias )->( dbInfo( n, x ) )
   METHOD dbIsShared() INLINE ::dbInfo( DBI_SHARED )
   METHOD dbIsFLocked() INLINE ::dbInfo( DBI_ISFLOCK )
   METHOD dbLockCount() INLINE ::dbInfo( DBI_LOCKCOUNT )
   METHOD dbFullPath() INLINE ::dbInfo( DBI_FULLPATH )
   METHOD dbGetAlias() INLINE ::Alias
   METHOD dbRecordInfo( n, x ) INLINE ( ::Alias )->( dbRecordInfo( n, NIL, x ) )
   METHOD IsRLocked( n ) INLINE ( ::Alias )->( dbRecordInfo( DBRI_LOCKED, n ) )
   METHOD IsRUpdated( n ) INLINE ( ::Alias )->( dbRecordInfo( DBRI_UPDATED, n ) )

   METHOD dbOrderInfo( n, x, u ) INLINE ( ::Alias )->( dbOrderInfo( n, ::cOrderFile, x, u ) )
   METHOD OrderCount() INLINE ( ::Alias )->( dbOrderInfo( DBOI_ORDERCOUNT, ::cOrderFile ) )
   METHOD AutoOpen( l ) INLINE ( ::Alias )->( dbOrderInfo( DBOI_AUTOOPEN, ::cOrderFile, NIL, l ) )
   METHOD AutoShare( l ) INLINE ( ::Alias )->( dbOrderInfo( DBOI_AUTOSHARE, ::cOrderFile, NIL, l ) )
   METHOD ordSetFocus( xTag ) INLINE ( ::Alias )->( ordSetFocus( xTag ) )
   METHOD ordName( n ) INLINE ( ::Alias )->( ordName( n, ::cOrderBag ) )
   METHOD ordNumber( c ) INLINE ( ::Alias )->( ordNumber( c, ::cOrderBag ) )
   METHOD ordIsUnique( x ) INLINE ( ::Alias )->( ordIsUnique( x, ::cOrderBag ) )
   METHOD ordSkipUnique( n ) INLINE ( ::Alias )->( ordSkipUnique( n ) )
   METHOD ordSetRelation( n, b, c ) INLINE ( ::Alias )->( ordSetRelation( n, b, c ) )
   METHOD ordScope( n, x ) INLINE ( ::Alias )->( ordScope( n, x ) )
   METHOD SetTopScope( x ) INLINE ( ::Alias )->( ordScope( TOPSCOPE, x ) )
   METHOD SetBottomScope( x ) INLINE ( ::Alias )->( ordScope( BOTTOMSCOPE, x ) )
   METHOD KillScope() INLINE ( ::Alias )->( ordScope( TOPSCOPE, NIL ) ), ;
      ( ::Alias )->( ordScope( BOTTOMSCOPE, NIL ) )
   METHOD AddOrder( cTag, cKey, cLabel, cFor, cWhile, lUnique, bEval, nInterval, cOrderFile )
   METHOD GetOrder( xOrder )
   METHOD GetOrderLabels()
   METHOD SetOrder( xTag )
   METHOD Reindex()
   METHOD FastReindex()

   METHOD CreateTable( cFile )
   METHOD AddField( cName, cType, nLen, nDec )
   METHOD GenTable()

   ERROR HANDLER OnError( ... )

   HIDDEN:
   METHOD SetFields( lBlank )
   METHOD Rebuild( bBuild )

ENDCLASS

METHOD New( cDBF, cAlias, cOrderBag, cDriver, lNet, cPath, lNew, lReadOnly ) CLASS HBTable

   LOCAL cOldDriver

   DEFAULT lNet TO .F.
   DEFAULT lNew TO .T.
   DEFAULT lReadOnly TO .F.
   DEFAULT cDriver TO "DBFCDX"
   DEFAULT cPath TO Set( _SET_DEFAULT )
   DEFAULT cAlias TO WithoutExt( cDBF )
   DEFAULT cOrderBag TO WithoutExt( cDBF )

   IF ! Empty( cPath ) .AND. ! Right( cPath, 1 ) $ "/\:"
      cPath += hb_ps()
   ENDIF
   ::IsNew := lNew
   ::IsNet := lNet
   ::IsReadOnly := lReadOnly
   ::cDBF := cDBF
   ::cPath := cPath
   ::Alias := cAlias
   ::Driver := cDriver
   ::cOrderBag := WithoutExt( cOrderBag )
   cOldDriver := rddSetDefault( cDriver )
   ::cOrderFile := ::cOrderBag + ordBagExt()
   rddSetDefault( cOldDriver )
   ::aOrders := {}

   RETURN Self

METHOD Open() CLASS HBTable

   LOCAL cFile := ::cDBF

   IF ! Empty( ::cPath ) .AND. ( File( ::cPath + cFile ) .OR. File( ::cPath + cFile + ".dbf" ) )
      cFile := ::cPath + cFile
   ENDIF
   dbUseArea( ::IsNew, ::Driver, cFile, ::Alias, ::IsNet, ::IsReadOnly )
   IF NetErr()
      Alert( _NET_USE_FAIL_MSG )
      RETURN .F.
   ENDIF

   dbSelectArea( ::Alias )
   ::Area := Select()
   IF File( ::cPath + ::cOrderFile )
      ordListClear()
      ordListAdd( ::cPath + ::cOrderBag )
      ordSetFocus( 1 )
   ENDIF
   ::Buffer := Array( FCount() )
   ::aStruc := dbStruct()
   ::dbMove( _DB_TOP )

   RETURN .T.

METHOD dbMove( nWhere ) CLASS HBTable

   DEFAULT nWhere TO 0
   DO CASE
   CASE nWhere == 0
      ( ::Alias )->( dbSkip( 0 ) )
   CASE nWhere == _DB_TOP
      ::GoTop()
   CASE nWhere == _DB_BOTTOM
      ::GoBottom()
   CASE nWhere == _DB_BOF
      ::GoTop()
      ( ::Alias )->( dbSkip( -1 ) )
   CASE nWhere == _DB_EOF
      ::GoBottom()
      ( ::Alias )->( dbSkip( 1 ) )
   OTHERWISE
      ::Goto( nWhere )
   ENDCASE

   RETURN NIL

// An object of a new class that has the fields of the table as variables.
METHOD FldInit() CLASS HBTable

   LOCAL oClass, oNew, aField, cData

   oClass := HBClass():New( ::Alias, { "HBTable" } )
   FOR EACH aField IN ::aStruc
      oClass:AddData( aField[ 1 ], NIL, NIL, HB_OO_CLSTP_EXPORTED )
   NEXT
   oClass:Create()

   oNew := oClass:Instance()
   FOR EACH cData IN { "Buffer", "Alias", "Area", "aStruc", "cDBF", "cOrderBag", "cOrderFile", ;
         "cPath", "Driver", "IsNew", "IsReadOnly", "IsNet", "BlankBuffer", "aOrders", "oParent" }
      __objSendMsg( oNew, "_" + cData, __objSendMsg( Self, cData ) )
   NEXT
   dbSelectArea( oNew:Alias )
   oNew:dbMove( _DB_TOP )
   oNew:Read()

   RETURN oNew

// Puts the current record or an empty one into the buffer and variables.
METHOD SetFields( lBlank ) CLASS HBTable

   LOCAL nRecord := ::RecNo()
   LOCAL nField, cName

   IF lBlank
      ::dbMove( _DB_EOF )
   ENDIF
   FOR nField := 1 TO Len( ::Buffer )
      ::Buffer[ nField ] := ( ::Alias )->( FieldGet( nField ) )
      cName := ( ::Alias )->( FieldName( nField ) )
      IF __objHasMsg( Self, "_" + cName )
         __objSendMsg( Self, "_" + cName, ::Buffer[ nField ] )
      ENDIF
   NEXT
   IF lBlank
      ::Goto( nRecord )
   ENDIF

   RETURN NIL

METHOD Read( lKeep ) CLASS HBTable

   DEFAULT lKeep TO .F.
   ::SetFields( .F. )
   IF lKeep .OR. ::lMonitor
      AAdd( ::ReadBuffers, { ::RecNo(), AClone( ::Buffer ) } )
   ENDIF

   RETURN NIL

METHOD ReadBlank( lKeep ) CLASS HBTable

   DEFAULT lKeep TO .F.
   ::SetFields( .T. )
   IF lKeep .OR. ::lMonitor
      AAdd( ::ReadBuffers, { ::LastRec() + 1, AClone( ::Buffer ) } )
   ENDIF

   RETURN NIL

// Writes the variables into the record.
METHOD Write( lKeep ) CLASS HBTable

   LOCAL aOld := {}, aNew := {}
   LOCAL nField, cName

   DEFAULT lKeep TO .F.
   FOR nField := 1 TO ( ::Alias )->( FCount() )
      cName := ( ::Alias )->( FieldName( nField ) )
      AAdd( aOld, ( ::Alias )->( FieldGet( nField ) ) )
      AAdd( aNew, iif( __objHasMsg( Self, "_" + cName ), __objSendMsg( Self, cName ), aOld[ nField ] ) )
   NEXT
   IF ! ::BufWrite( aNew )
      RETURN .F.
   ENDIF
   IF lKeep .OR. ::lMonitor
      AAdd( ::WriteBuffers, { ::RecNo(), aOld } )
   ENDIF

   RETURN .T.

METHOD BufWrite( aBuffer ) CLASS HBTable

   LOCAL xOrder, nField

   DEFAULT aBuffer TO ::Buffer
   IF ::IsNet .AND. ! ( ::Alias )->( NetRecLock() )
      RETURN .F.
   ENDIF
   xOrder := ( ::Alias )->( ordSetFocus( 0 ) )
   FOR nField := 1 TO Len( aBuffer )
      ( ::Alias )->( FieldPut( nField, aBuffer[ nField ] ) )
   NEXT
   ( ::Alias )->( dbSkip( 0 ) )
   IF ::IsNet
      ( ::Alias )->( dbRUnlock() )
   ENDIF
   ( ::Alias )->( ordSetFocus( xOrder ) )

   RETURN .T.

METHOD Delete( lKeep ) CLASS HBTable

   LOCAL lDeleted := Set( _SET_DELETED, .F. )
   LOCAL lDone := .T.

   DEFAULT lKeep TO .F.
   ::Read()
   IF ::IsNet
      lDone := ( ::Alias )->( NetDelete() )
      ( ::Alias )->( dbUnlock() )
   ELSE
      ( ::Alias )->( dbDelete() )
   ENDIF
   IF lDone .AND. ( lKeep .OR. ::lMonitor )
      AAdd( ::DeleteBuffers, { ::RecNo(), AClone( ::Buffer ) } )
   ENDIF
   Set( _SET_DELETED, lDeleted )

   RETURN lDone

// While it is on, Read(), Write() and Delete() keep what Undo() needs.
METHOD SetMonitor( lOn ) CLASS HBTable

   LOCAL lOld := ::lMonitor

   ::lMonitor := lOn

   RETURN lOld

// Takes back the last nLevel changes of a kind, without nLevel all.
METHOD Undo( nBuffer, nLevel ) CLASS HBTable

   LOCAL nRecord := ::RecNo()
   LOCAL lDeleted := Set( _SET_DELETED, .F. )
   LOCAL lDone := .F.
   LOCAL aList, aItem

   DEFAULT nBuffer TO _WRITE_BUFFER
   aList := iif( nBuffer == _DELETE_BUFFER, ::DeleteBuffers, ;
      iif( nBuffer == _WRITE_BUFFER, ::WriteBuffers, {} ) )
   IF Empty( nLevel )
      nLevel := Len( aList )
   ENDIF

   DO WHILE nLevel > 0 .AND. Len( aList ) > 0
      aItem := ATail( aList )
      ::Goto( aItem[ 1 ] )
      IF nBuffer == _DELETE_BUFFER
         lDone := ( ::Alias )->( NetRecall() )
      ELSEIF ! ( lDone := ::BufWrite( aItem[ 2 ] ) )
         Alert( "Rollback Failed..." )
      ENDIF
      IF ! lDone
         EXIT
      ENDIF
      ASize( aList, Len( aList ) - 1 )
      nLevel--
   ENDDO

   Set( _SET_DELETED, lDeleted )
   ( ::Alias )->( dbUnlock() )
   ::Goto( nRecord )
   ::Read()

   RETURN lDone

METHOD SetFilter( cFilter ) CLASS HBTable

   IF cFilter == NIL
      ( ::Alias )->( dbClearFilter() )
   ELSE
      ( ::Alias )->( dbSetFilter( CompileText( cFilter ), cFilter ) )
   ENDIF

   RETURN NIL

METHOD AddChild( oChild, cKey ) CLASS HBTable

   AAdd( ::aChildren, { oChild, cKey } )
   oChild:oParent := Self
   ( ::Alias )->( ordSetRelation( oChild:Alias, CompileText( cKey ), cKey ) )

   RETURN NIL

METHOD AddOrder( cTag, cKey, cLabel, cFor, cWhile, lUnique, bEval, nInterval, cOrderFile ) CLASS HBTable

   LOCAL oOrder

   DEFAULT cOrderFile TO ::cOrderBag
   oOrder := HBOrder():New( cTag, cKey, cLabel, cFor, cWhile, lUnique, bEval, nInterval, cOrderFile )
   oOrder:oTable := Self
   AAdd( ::aOrders, oOrder )

   RETURN oOrder

METHOD GetOrder( xOrder ) CLASS HBTable

   LOCAL nAt := 0

   IF HB_ISSTRING( xOrder )
      nAt := AScan( ::aOrders, {| oOrder | oOrder:Tag == xOrder } )
   ELSEIF HB_ISNUMERIC( xOrder )
      nAt := xOrder
   ENDIF

   RETURN ::aOrders[ Max( nAt, 1 ) ]

METHOD GetOrderLabels() CLASS HBTable

   LOCAL aLabels := {}

   AEval( ::aOrders, {| oOrder | AAdd( aLabels, oOrder:Label ) } )

   RETURN aLabels

// Takes a name, a number or an object of an order.
METHOD SetOrder( xTag ) CLASS HBTable

   LOCAL xOld := ( ::Alias )->( ordSetFocus() )

   DO CASE
   CASE HB_ISSTRING( xTag )
      ( ::Alias )->( ordSetFocus( xTag ) )
   CASE HB_ISNUMERIC( xTag ) .AND. xTag > 0
      ::GetOrder( xTag ):SetFocus()
   CASE HB_ISOBJECT( xTag )
      xTag:SetFocus()
   OTHERWISE
      ( ::Alias )->( ordSetFocus( 0 ) )
   ENDCASE

   RETURN xOld

// Creates all orders of AddOrder() again in a new file.
METHOD Reindex() CLASS HBTable

   IF Len( ::aOrders ) == 0
      RETURN ::Rebuild( NIL )
   ENDIF

   RETURN ::Rebuild( {|| ( ::Alias )->( ordListClear() ), FErase( ::cPath + ::cOrderFile ), ;
      AEval( ::aOrders, {| oOrder | oOrder:Create() } ) } )

// Rebuilds the orders the index file has.
METHOD FastReindex() CLASS HBTable

   RETURN ::Rebuild( {|| ( ::Alias )->( ordListRebuild() ) } )

// Runs the block with the table open for this program alone.
METHOD Rebuild( bBuild ) CLASS HBTable

   LOCAL nOldArea := Select()
   LOCAL lOwn := nOldArea == Select( ::Alias )
   LOCAL xOrder := ( ::Alias )->( ordSetFocus() )
   LOCAL lNet := ::IsNet
   LOCAL lDone := .T.

   IF bBuild != NIL
      ::Kill()
      ::IsNet := .F.
      IF ( lDone := ::Open() )
         Eval( bBuild )
         ::Kill()
      ENDIF
      ::IsNet := lNet
      lDone := ::Open() .AND. lDone
   ENDIF
   IF lDone
      ( ::Alias )->( ordSetFocus( xOrder ) )
      ::GoTop()
      ( ::Alias )->( dbUnlock() )
   ENDIF
   dbSelectArea( iif( lOwn, ::Alias, nOldArea ) )

   RETURN lDone

METHOD CreateTable( cFile ) CLASS HBTable

   ::cDBF := cFile
   ::aStruc := {}
   ::aOrders := {}

   RETURN Self

METHOD AddField( cName, cType, nLen, nDec ) CLASS HBTable

   AAdd( ::aStruc, { cName, cType, nLen, nDec } )

   RETURN NIL

METHOD GenTable() CLASS HBTable

   dbCreate( ::cDBF, ::aStruc, ::Driver )

   RETURN NIL

// Fields of a table without FldInit() work as variables too.
METHOD OnError( ... ) CLASS HBTable

   LOCAL cName := __GetMessage()
   LOCAL aParams := hb_AParams()
   LOCAL lAssign := Left( cName, 1 ) == "_" .AND. Len( aParams ) > 0
   LOCAL nField, oError

   IF lAssign
      cName := SubStr( cName, 2 )
   ENDIF
   IF Select( ::Alias ) > 0 .AND. ( nField := ( ::Alias )->( FieldPos( cName ) ) ) > 0
      IF lAssign
         ( ::Alias )->( FieldPut( nField, aParams[ 1 ] ) )
      ENDIF
      RETURN ( ::Alias )->( FieldGet( nField ) )
   ENDIF

   oError := ErrorNew()
   oError:Args := { Self, cName }
   oError:CanSubstitute := .T.
   oError:GenCode := EG_NOVARMETHOD
   oError:Description := "Invalid class member"
   oError:Operation := "HBTable:" + cName
   oError:Severity := ES_ERROR
   oError:SubCode := -1
   oError:SubSystem := "HBTable"

   RETURN Eval( ErrorBlock(), oError )

// ----- order ---------------------------------------------------------------

CLASS HBOrder

   DATA oTable
   DATA cOrderBag
   DATA Label, Tag
   DATA cKey, bKey
   DATA cFor, bFor
   DATA cWhile, bWhile
   DATA Unique INIT .F.
   DATA bEval
   DATA nInterval

   METHOD New( cTag, cKey, cLabel, cFor, cWhile, lUnique, bEval, nInterval, cOrderBag )
   METHOD Create()
   METHOD Alias() INLINE ::oTable:Alias
   METHOD SetFocus() INLINE ( ::Alias )->( ordSetFocus( ::Tag, ::cOrderBag ) )
   METHOD Destroy() INLINE ( ::Alias )->( ordDestroy( ::Tag, ::cOrderBag ) )
   METHOD ordDestroy() INLINE ( ::Alias )->( ordDestroy( ::Tag, ::cOrderBag ) )
   METHOD ordBagExt() INLINE ( ::Alias )->( ordBagExt() )
   METHOD ordFor() INLINE ( ::Alias )->( ordFor( ::Tag, ::cOrderBag ) )
   METHOD ordIsUnique() INLINE ( ::Alias )->( ordIsUnique( ::Tag, ::cOrderBag ) )
   METHOD ordKey() INLINE ( ::Alias )->( ordKey( ::Tag, ::cOrderBag ) )
   METHOD ordKeyCount() INLINE ( ::Alias )->( ordKeyCount( ::Tag, ::cOrderBag ) )
   METHOD ordKeyNo() INLINE ( ::Alias )->( ordKeyNo( ::Tag, ::cOrderBag ) )
   METHOD ordKeyVal() INLINE ( ::Alias )->( ordKeyVal( ::Tag, ::cOrderBag ) )

ENDCLASS

METHOD New( cTag, cKey, cLabel, cFor, cWhile, lUnique, bEval, nInterval, cOrderBag ) CLASS HBOrder

   DEFAULT cKey TO ".T."
   DEFAULT cFor TO ".T."
   DEFAULT cWhile TO ".T."
   DEFAULT lUnique TO .F.
   DEFAULT bEval TO {|| .T. }
   DEFAULT nInterval TO 1
   DEFAULT cLabel TO cTag

   ::cOrderBag := cOrderBag
   ::Tag := cTag
   ::Label := cLabel
   ::cKey := cKey
   ::bKey := CompileText( cKey )
   ::cFor := cFor
   ::bFor := CompileText( cFor )
   ::cWhile := cWhile
   ::bWhile := CompileText( cWhile )
   ::Unique := lUnique
   ::bEval := bEval
   ::nInterval := nInterval

   RETURN Self

METHOD Create() CLASS HBOrder

   LOCAL lAll := ::cFor == ".T."
   LOCAL cBag := ::cOrderBag

   DEFAULT cBag TO ::oTable:cOrderBag
   ( ::Alias )->( ordCondSet( iif( lAll, NIL, ::cFor ), iif( lAll, NIL, ::bFor ), .T., ;
      iif( ::cWhile == ".T.", NIL, ::bWhile ), ::bEval, ::nInterval ) )
   ( ::Alias )->( ordCreate( ::oTable:cPath + cBag, ::Tag, ::cKey, ::bKey, ::Unique ) )

   RETURN NIL

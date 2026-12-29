/*
 * object.prg – HBObject, the superclass of every class declared without
 * one (part of the rHarbour library), and the __obj*() functions.
 *
 * Written for rHarbour after the behavior of xHarbour's HBObject: an
 * unknown message sent to an object goes to MsgNotFound(), which raises
 * the error "Message not found" with the operation CLASS:MESSAGE.
 */
/*
 * SPDX-License-Identifier: GPL-2.0-or-later
 *
 * Parts of this file come from xHarbour (source/rtl/tobject.prg,
 * objfunc.prg) and were changed for rHarbour in 2026:
 *
 * Copyright 1999 Eddie Runia <eddie@runia.com>
 * Copyright 2000 J. Lefebvre <jfl@mafact.com> & RA. Cuylen <rac@mafact.com>
 * Copyright 2002 Ron Pinkas <ron@ronpinkas.com>
 * Copyright 2003 Francesco Saverio Giudice <info@fsgiudice.com>
 *
 * They keep the license of xHarbour: the GNU GPL version 2 or any later
 * version, with the special exception of the Harbour Project. See the
 * files LICENSE, LICENSE-EXCEPTION and NOTICE.md.
 */

#include "hboo.ch"
#include "error.ch"

FUNCTION HBObject()

   STATIC s_oClass

   IF s_oClass == NIL
      s_oClass := HBClass():New( "HBObject" )
      s_oClass:AddMethod( "Copy", @Copy() )
      s_oClass:AddMethod( "DeepCopy", @DeepCopy() )
      s_oClass:AddMethod( "IsKindOf", @IsKindOf() )
      s_oClass:AddMethod( "Error", @Error() )
      s_oClass:AddMethod( "MsgNotFound", @MsgNotFound() )
      s_oClass:AddMethod( "IsDerivedFrom", @IsKindOf() )
      s_oClass:AddInline( "Init", {| Self | Self } )
      s_oClass:AddInline( "AsString", {| Self | Self:ClassName + " Object" } )
      s_oClass:AddInline( "AsExpStr", {| Self | Self:AsString() } )
      s_oClass:AddInline( "BasicSize", {| Self | __Cls_CntData( Self:ClassH ) } )
      s_oClass:AddInline( "IsEqual", {| Self, o | Self == o } )
      s_oClass:AddInline( "IsScalar", {| Self | ( Self ), .F. } )
      s_oClass:AddVirtual( "Eval" )
      s_oClass:AddVirtual( "Exec" )
      s_oClass:AddDelegate( "New", "Init" )
      s_oClass:SetOnError( @ErrorHandler() )
      s_oClass:Create()
   ENDIF

   RETURN __ClsInst( s_oClass:hClass )

/* Copy(): a new object with the same instance variables. */
STATIC FUNCTION Copy()

   RETURN __ObjCopy( QSelf() )

STATIC FUNCTION DeepCopy()

   RETURN __ObjClone( QSelf() )

STATIC FUNCTION IsKindOf( xSuper )

   RETURN __ObjDerivedFrom( QSelf(), xSuper )

STATIC FUNCTION Error( cDesc, cClassName, cMsg, nSubCode, aArgs )

   LOCAL nGenCode := EG_NOMETHOD

   IF nSubCode == NIL
      nSubCode := 1004
   ENDIF
   IF nSubCode == 1005
      nGenCode := EG_NOVARMETHOD
   ENDIF

   RETURN Eval( ErrorBlock(), ErrorNew( "BASE", nGenCode, nSubCode, cClassName + ":" + cMsg, cDesc, ;
      aArgs, ProcFile( 3 ), ProcName( 3 ), ProcLine( 3 ) ) )

/* The error handler: the message goes to MsgNotFound(). */
STATIC FUNCTION ErrorHandler()

   RETURN QSelf():MsgNotFound( __GetMessage() )

STATIC FUNCTION MsgNotFound( cMsg )

   LOCAL Self := QSelf()

   RETURN ::Error( "Message not found", __ObjGetClsName( Self ), cMsg, iif( Left( cMsg, 1 ) == "_", 1005, 1004 ) )

FUNCTION __ObjDerivedFrom( oObject, xSuper )

   LOCAL cClassName

   IF ValType( oObject ) != "O"
      __errRT_BASE( EG_ARG, 3101, NIL, ProcName( 0 ) )
   ENDIF
   IF ValType( xSuper ) == "O"
      cClassName := xSuper:ClassName()
   ELSEIF ValType( xSuper ) == "C"
      cClassName := Upper( xSuper )
   ELSE
      __errRT_BASE( EG_ARG, 3101, NIL, ProcName( 0 ) )
   ENDIF

   RETURN __ClsParent( oObject:ClassH, cClassName )

FUNCTION __ObjHasData( oObject, cSymbol )

   IF ValType( oObject ) != "O" .OR. ValType( cSymbol ) != "C"
      __errRT_BASE( EG_ARG, 3101, NIL, ProcName( 0 ) )
   ENDIF

   RETURN __ObjHasMsg( oObject, cSymbol ) .AND. __ObjHasMsg( oObject, "_" + cSymbol )

FUNCTION __ObjHasMethod( oObject, cSymbol )

   IF ValType( oObject ) != "O" .OR. ValType( cSymbol ) != "C"
      __errRT_BASE( EG_ARG, 3101, NIL, ProcName( 0 ) )
   ENDIF

   RETURN __ObjHasMsg( oObject, cSymbol ) .AND. ! __ObjHasMsg( oObject, "_" + cSymbol )

/* The messages of oObject, sorted: with lData (default .T.) the variables
   (messages that have an assign message "_" + name), else the methods.
   nRange and nScope select as for ClassSel(). */
FUNCTION __ObjGetMsgList( oObject, lData, nRange, nScope )

   LOCAL aAll, aResult, cMsg, n
   LOCAL lScope := __SetClassScope( .F. )

   IF ValType( oObject ) != "O"
      __errRT_BASE( EG_ARG, 3101, NIL, ProcName( 0 ) )
   ENDIF
   IF ValType( lData ) != "L"
      lData := .T.
   ENDIF

   aAll := ASort( oObject:ClassSel( nRange, nScope ) )
   aResult := {}
   FOR n := 1 TO Len( aAll )
      cMsg := aAll[ n ]
      IF Left( cMsg, 1 ) == "_"
         EXIT
      ENDIF
      IF ( AScan( aAll, {| c | c == "_" + cMsg } ) > 0 ) == lData
         AAdd( aResult, cMsg )
      ENDIF
   NEXT

   __SetClassScope( lScope )

   RETURN aResult

FUNCTION __ObjGetMethodList( oObject, nScope )

   IF ValType( oObject ) != "O"
      __errRT_BASE( EG_ARG, 3101, NIL, ProcName( 0 ) )
   ENDIF

   RETURN __ObjGetMsgList( oObject, .F., HB_MSGLISTALL, nScope )

/* { { cName, xValue }, ... } of the variables of oObject not named in
   aExcept. */
FUNCTION __ObjGetValueList( oObject, aExcept, nScope )

   LOCAL aNames, aResult := {}, n
   LOCAL lScope := __SetClassScope( .F. )

   IF ValType( oObject ) != "O"
      __errRT_BASE( EG_ARG, 3101, NIL, ProcName( 0 ) )
   ENDIF
   IF ValType( aExcept ) != "A"
      aExcept := {}
   ENDIF

   aNames := __ObjGetMsgList( oObject, .T., HB_MSGLISTALL, nScope )
   FOR n := 1 TO Len( aNames )
      IF AScan( aExcept, {| c | c == aNames[ n ] } ) == 0
         AAdd( aResult, { aNames[ n ], __ObjSendMsg( oObject, aNames[ n ] ) } )
      ENDIF
   NEXT

   __SetClassScope( lScope )

   RETURN aResult

/* As __ObjGetMsgList(), rows of HB_OO_DATA_* with the kinds and scopes of
   the messages; the ones with a scope of nNoScope are left out. */
FUNCTION __ObjGetMsgFullList( oObject, lData, nRange, nScope, nNoScope )

   LOCAL aAll, aResult := {}, aMsg
   LOCAL aNames
   LOCAL lScope := __SetClassScope( .F. )

   IF ValType( oObject ) != "O"
      __errRT_BASE( EG_ARG, 3101, NIL, ProcName( 0 ) )
   ENDIF
   IF ValType( nNoScope ) != "N"
      nNoScope := 0
   ENDIF

   aNames := __ObjGetMsgList( oObject, lData, nRange, nScope )
   aAll := oObject:ClassFullSel( nRange, nScope )
   ASort( aAll, , , {| x, y | x[ HB_OO_DATA_SYMBOL ] < y[ HB_OO_DATA_SYMBOL ] } )
   FOR EACH aMsg IN aAll
      IF AScan( aNames, {| c | c == aMsg[ HB_OO_DATA_SYMBOL ] } ) > 0 .AND. ;
            hb_bitAnd( aMsg[ HB_OO_DATA_SCOPE ], nNoScope ) == 0
         AAdd( aResult, aMsg )
      ENDIF
   NEXT

   __SetClassScope( lScope )

   RETURN aResult

/* Rows { cName, xValue, nType, nScope } of the variables. */
FUNCTION __ObjGetValueFullList( oObject, aExcept, nScope, nNoScope )

   LOCAL aAll, aResult := {}, aMsg
   LOCAL lScope := __SetClassScope( .F. )

   IF ValType( aExcept ) != "A"
      aExcept := {}
   ENDIF
   aAll := __ObjGetMsgFullList( oObject, .T., HB_MSGLISTALL, nScope, nNoScope )
   FOR EACH aMsg IN aAll
      IF AScan( aExcept, {| c | c == aMsg[ HB_OO_DATA_SYMBOL ] } ) == 0
         aMsg[ HB_OO_DATA_VALUE ] := __ObjSendMsg( oObject, aMsg[ HB_OO_DATA_SYMBOL ] )
         AAdd( aResult, aMsg )
      ENDIF
   NEXT

   __SetClassScope( lScope )

   RETURN aResult

/* Assigns the { cName, xValue } pairs of aData to oObject. */
FUNCTION __ObjSetValueList( oObject, aData )

   LOCAL n

   IF ValType( oObject ) != "O"
      __errRT_BASE( EG_ARG, 3101, NIL, ProcName( 0 ) )
   ELSE
      FOR n := 1 TO Len( aData )
         __ObjSendMsg( oObject, "_" + aData[ n ][ HB_OO_DATA_SYMBOL ], aData[ n ][ HB_OO_DATA_VALUE ] )
      NEXT
   ENDIF

   RETURN oObject

FUNCTION __ObjAddMethod( oObject, cSymbol, pFunc, nScope, lPersistent )

   IF ValType( oObject ) != "O" .OR. ValType( cSymbol ) != "C" .OR. ValType( pFunc ) != "P"
      __errRT_BASE( EG_ARG, 3101, NIL, ProcName( 0 ) )
   ELSEIF ! __ObjHasMsg( oObject, cSymbol )
      IF PCount() < 4
         nScope := HB_OO_CLSTP_EXPORTED
      ENDIF
      __ClsAddMsg( oObject:ClassH, cSymbol, pFunc, HB_OO_MSG_METHOD, NIL, nScope, lPersistent )
   ENDIF

   RETURN oObject

FUNCTION __ObjAddInline( oObject, cSymbol, bInline, nScope, lPersistent )

   IF ValType( oObject ) != "O" .OR. ValType( cSymbol ) != "C"
      __errRT_BASE( EG_ARG, 3101, NIL, ProcName( 0 ) )
   ELSEIF ! __ObjHasMsg( oObject, cSymbol )
      IF PCount() < 4
         nScope := HB_OO_CLSTP_EXPORTED
      ENDIF
      __ClsAddMsg( oObject:ClassH, cSymbol, bInline, HB_OO_MSG_INLINE, NIL, nScope, lPersistent )
   ENDIF

   RETURN oObject

FUNCTION __ObjAddData( oObject, cSymbol, nScope, lPersistent )

   LOCAL hClass

   IF ValType( oObject ) != "O" .OR. ValType( cSymbol ) != "C"
      __errRT_BASE( EG_ARG, 3101, NIL, ProcName( 0 ) )
   ELSEIF ! __ObjHasMsg( oObject, cSymbol ) .AND. ! __ObjHasMsg( oObject, "_" + cSymbol )
      hClass := oObject:ClassH
      IF PCount() < 3
         nScope := HB_OO_CLSTP_EXPORTED
      ENDIF
      __ClsAddMsg( hClass, cSymbol, __Cls_IncData( hClass ), HB_OO_MSG_PROPERTY, NIL, nScope, lPersistent )
   ENDIF

   RETURN oObject

/* An inline block that serves both cSymbol and "_" + cSymbol. */
FUNCTION __ObjAddAccessAssign( oObject, cSymbol, bInline, nScope, lPersistent )

   LOCAL hClass

   IF ValType( oObject ) != "O" .OR. ValType( cSymbol ) != "C"
      __errRT_BASE( EG_ARG, 3101, NIL, ProcName( 0 ) )
   ELSEIF ! __ObjHasMsg( oObject, cSymbol ) .AND. ! __ObjHasMsg( oObject, "_" + cSymbol )
      hClass := oObject:ClassH
      __ClsAddMsg( hClass, cSymbol, bInline, HB_OO_MSG_INLINE, NIL, nScope, lPersistent )
      __ClsAddMsg( hClass, "_" + cSymbol, bInline, HB_OO_MSG_INLINE, NIL, HB_OO_CLSTP_EXPORTED )
   ENDIF

   RETURN oObject

FUNCTION __ObjModMethod( oObject, cSymbol, pFunc )

   IF ValType( oObject ) != "O" .OR. ValType( cSymbol ) != "C" .OR. ValType( pFunc ) != "P"
      __errRT_BASE( EG_ARG, 3101, NIL, ProcName( 0 ) )
   ELSEIF __ObjHasMethod( oObject, cSymbol )
      __ClsModMsg( oObject, cSymbol, pFunc )
   ENDIF

   RETURN oObject

FUNCTION __ObjModInline( oObject, cSymbol, bInline )

   IF ValType( oObject ) != "O" .OR. ValType( cSymbol ) != "C" .OR. ValType( bInline ) != "B"
      __errRT_BASE( EG_ARG, 3101, NIL, ProcName( 0 ) )
   ELSEIF __ObjHasMethod( oObject, cSymbol )
      __ClsModMsg( oObject, cSymbol, bInline )
   ENDIF

   RETURN oObject

FUNCTION __ObjDelMethod( oObject, cSymbol )

   IF ValType( oObject ) != "O" .OR. ValType( cSymbol ) != "C"
      __errRT_BASE( EG_ARG, 3101, NIL, ProcName( 0 ) )
   ELSEIF __ObjHasMethod( oObject, cSymbol )
      __ClsDelMsg( oObject:ClassH, cSymbol )
   ENDIF

   RETURN oObject

FUNCTION __ObjDelInline( oObject, cSymbol )

   RETURN __ObjDelMethod( oObject, cSymbol )

FUNCTION __ObjDelData( oObject, cSymbol )

   IF ValType( oObject ) != "O" .OR. ValType( cSymbol ) != "C"
      __errRT_BASE( EG_ARG, 3101, NIL, ProcName( 0 ) )
   ELSEIF __ObjHasData( oObject, cSymbol )
      __ClsDelMsg( oObject:ClassH, cSymbol )
      __ClsDelMsg( oObject:ClassH, "_" + cSymbol )
      __Cls_DecData( oObject:ClassH )
   ENDIF

   RETURN oObject

/* Replaces the message cMsg, or adds it when the class has none. */
FUNCTION __ObjSetMethod( oObject, cMsg, xFunc, nScope )

   IF ValType( oObject ) != "O" .OR. ValType( cMsg ) != "C" .OR. ! ValType( xFunc ) $ "BP"
      __errRT_BASE( EG_ARG, 3101, NIL, ProcName( 0 ) )
   ENDIF
   IF __ObjHasMsg( oObject, cMsg )
      __ClsModMsg( oObject, cMsg, xFunc )
   ELSE
      __ClsAddMsg( oObject, cMsg, xFunc, iif( ValType( xFunc ) == "B", HB_OO_MSG_INLINE, HB_OO_MSG_METHOD ), NIL, nScope )
   ENDIF

   RETURN oObject

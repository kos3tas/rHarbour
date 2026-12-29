/*
 * class.prg – HBClass, the class that builds classes (part of the
 * rHarbour library). hbclass.ch creates one for every CLASS declaration:
 * New() starts it, the Add*() methods collect the messages and Create()
 * makes the class with __ClsNew() and __ClsAddMsg().
 *
 * Written for rHarbour after the behavior of xHarbour's HBClass: a class
 * without superclasses keeps instance variable 1 free, the instance
 * variables of a subclass follow those of its superclasses, SUPER and
 * __SUPER cast to the first superclass, and DATA AS LOGICAL / NUMERIC
 * start as .F. / 0.
 */
/*
 * SPDX-License-Identifier: GPL-2.0-or-later
 *
 * Parts of this file come from xHarbour (source/rtl/tclass.prg) and were
 * changed for rHarbour in 2026:
 *
 * Copyright 1999 Antonio Linares <alinares@fivetech.com>
 * Copyright 1999 Eddie Runia <eddie@runia.com>
 * Copyright 2000 J. Lefebvre <jfl@mafact.com> & RA. Cuylen <rac@mafact.com>
 *
 * They keep the license of xHarbour: the GNU GPL version 2 or any later
 * version, with the special exception of the Harbour Project. See the
 * files LICENSE, LICENSE-EXCEPTION and NOTICE.md.
 */

#include "hboo.ch"
#include "error.ch"

FUNCTION HBClass()

   STATIC s_hClass

   IF s_hClass == NIL
      s_hClass := __ClsNew( "HBCLASS", 14, 0 )
      __ClsAddMsg( s_hClass, "New"            , @New()            , HB_OO_MSG_METHOD )
      __ClsAddMsg( s_hClass, "Create"         , @Create()         , HB_OO_MSG_METHOD )
      __ClsAddMsg( s_hClass, "AddData"        , @AddData()        , HB_OO_MSG_METHOD )
      __ClsAddMsg( s_hClass, "AddMultiData"   , @AddMultiData()   , HB_OO_MSG_METHOD )
      __ClsAddMsg( s_hClass, "AddClassData"   , @AddClassData()   , HB_OO_MSG_METHOD )
      __ClsAddMsg( s_hClass, "AddMultiClsData", @AddMultiClsData(), HB_OO_MSG_METHOD )
      __ClsAddMsg( s_hClass, "AddInline"      , @AddInline()      , HB_OO_MSG_METHOD )
      __ClsAddMsg( s_hClass, "AddMethod"      , @AddMethod()      , HB_OO_MSG_METHOD )
      __ClsAddMsg( s_hClass, "AddClsMethod"   , @AddClsMethod()   , HB_OO_MSG_METHOD )
      __ClsAddMsg( s_hClass, "AddVirtual"     , @AddVirtual()     , HB_OO_MSG_METHOD )
      __ClsAddMsg( s_hClass, "AddDelegate"    , @AddDelegate()    , HB_OO_MSG_METHOD )
      __ClsAddMsg( s_hClass, "AddFriend"      , @AddFriend()      , HB_OO_MSG_METHOD )
      __ClsAddMsg( s_hClass, "ModInline"      , @ModInline()      , HB_OO_MSG_METHOD )
      __ClsAddMsg( s_hClass, "ModMethod"      , @ModMethod()      , HB_OO_MSG_METHOD )
      __ClsAddMsg( s_hClass, "ModClsMethod"   , @ModMethod()      , HB_OO_MSG_METHOD )
      __ClsAddMsg( s_hClass, "Instance"       , @Instance()       , HB_OO_MSG_METHOD )
      __ClsAddMsg( s_hClass, "SetOnError"     , @SetOnError()     , HB_OO_MSG_METHOD )
      __ClsAddMsg( s_hClass, "SetDestructor"  , @SetDestructor()  , HB_OO_MSG_METHOD )
      __ClsAddMsg( s_hClass, "cSuper"         , {| Self | iif( Empty( Self:acSuper ), NIL, Self:acSuper[ 1 ] ) }, HB_OO_MSG_INLINE )
      __ClsAddMsg( s_hClass, "hClass"         ,  1, HB_OO_MSG_PROPERTY )
      __ClsAddMsg( s_hClass, "cName"          ,  2, HB_OO_MSG_PROPERTY )
      __ClsAddMsg( s_hClass, "aDatas"         ,  3, HB_OO_MSG_PROPERTY )
      __ClsAddMsg( s_hClass, "aMethods"       ,  4, HB_OO_MSG_PROPERTY )
      __ClsAddMsg( s_hClass, "aClsDatas"      ,  5, HB_OO_MSG_PROPERTY )
      __ClsAddMsg( s_hClass, "aClsMethods"    ,  6, HB_OO_MSG_PROPERTY )
      __ClsAddMsg( s_hClass, "aInlines"       ,  7, HB_OO_MSG_PROPERTY )
      __ClsAddMsg( s_hClass, "aVirtuals"      ,  8, HB_OO_MSG_PROPERTY )
      __ClsAddMsg( s_hClass, "aDelegates"     ,  9, HB_OO_MSG_PROPERTY )
      __ClsAddMsg( s_hClass, "acSuper"        , 10, HB_OO_MSG_PROPERTY )
      __ClsAddMsg( s_hClass, "nOnError"       , 11, HB_OO_MSG_PROPERTY )
      __ClsAddMsg( s_hClass, "nDestructor"    , 12, HB_OO_MSG_PROPERTY )
      __ClsAddMsg( s_hClass, "lFirst"         , 13, HB_OO_MSG_PROPERTY )
      __ClsAddMsg( s_hClass, "aFriends"       , 14, HB_OO_MSG_PROPERTY )
   ENDIF

   RETURN __ClsInst( s_hClass )

/* New( cClassName, [acSuper] ): superclasses by name or handle. */
STATIC FUNCTION New( cClassName, xSuper )

   LOCAL Self := QSelf()
   LOCAL n

   DO CASE
   CASE ValType( xSuper ) == "A"
      ::acSuper := xSuper
   CASE ValType( xSuper ) == "C" .AND. ! Empty( xSuper )
      ::acSuper := { xSuper }
   OTHERWISE
      ::acSuper := {}
   ENDCASE
   // Only names and handles count, up to the first other value.
   FOR n := 1 TO Len( ::acSuper )
      IF ! ValType( ::acSuper[ n ] ) $ "CN"
         ASize( ::acSuper, n - 1 )
         EXIT
      ENDIF
   NEXT
   ::cName       := Upper( cClassName )
   ::aDatas      := {}
   ::aMethods    := {}
   ::aClsDatas   := {}
   ::aClsMethods := {}
   ::aInlines    := {}
   ::aVirtuals   := {}
   ::aDelegates  := {}
   ::aFriends    := {}
   ::lFirst      := .T.

   RETURN Self

/* Create(): makes the class. */
STATIC PROCEDURE Create()

   LOCAL Self := QSelf()
   LOCAL hClass, ahSuper, xSuper, hSuper, n, aItem
   LOCAL nDataBegin := 0
   LOCAL nClassBegin := 0
   LOCAL nExtra := Len( ::aMethods ) + 2 * Len( ::aClsDatas ) + Len( ::aInlines ) + Len( ::aVirtuals )

   IF Empty( ::acSuper )
      hClass := __ClsNew( ::cName, Len( ::aDatas ) + 1, nExtra, , 1 )
      nDataBegin := 1
   ELSE
      ahSuper := Array( Len( ::acSuper ) )
      FOR n := 1 TO Len( ::acSuper )
         xSuper := ::acSuper[ n ]
         IF ValType( xSuper ) == "N"
            hSuper := xSuper
            ::acSuper[ n ] := __ClassName( xSuper )
         ELSE
            hSuper := __ClsGetHandleFromName( xSuper )
            IF hSuper == 0
               hSuper := __ClsInstSuper( Upper( xSuper ) )
            ENDIF
         ENDIF
         IF hSuper == 0
            __errRT_BASE( EG_ARG, 3101, "Could not locate super: " + xSuper, ProcName( 0 ) )
         ENDIF
         ahSuper[ n ] := hSuper
      NEXT
      hClass := __ClsNew( ::cName, Len( ::aDatas ), nExtra, ahSuper, 1 )
      FOR n := 1 TO Len( ahSuper )
         nDataBegin  += __Cls_CntData( ahSuper[ n ] )
         nClassBegin += __Cls_CntClsData( ahSuper[ n ] )
      NEXT
      __ClsAddMsg( hClass, "SUPER"  , 1, HB_OO_MSG_SUPER, ahSuper[ 1 ], HB_OO_CLSTP_EXPORTED )
      __ClsAddMsg( hClass, "__SUPER", 1, HB_OO_MSG_SUPER, ahSuper[ 1 ], HB_OO_CLSTP_EXPORTED )
   ENDIF
   ::hClass := hClass

   FOR EACH aItem IN ::aClsMethods
      __ClsAddMsg( hClass, aItem[ HB_OO_MTHD_SYMBOL ], aItem[ HB_OO_MTHD_PFUNCTION ], HB_OO_MSG_METHOD, NIL, aItem[ HB_OO_MTHD_SCOPE ] )
   NEXT
   FOR EACH aItem IN ::aDatas
      __ClsAddMsg( hClass, aItem[ HB_OO_DATA_SYMBOL ], HB_EnumIndex() + nDataBegin, HB_OO_MSG_PROPERTY, ;
         aItem[ HB_OO_DATA_VALUE ], aItem[ HB_OO_DATA_SCOPE ], aItem[ HB_OO_DATA_PERSISTENT ] )
   NEXT
   FOR EACH aItem IN ::aMethods
      __ClsAddMsg( hClass, aItem[ HB_OO_MTHD_SYMBOL ], aItem[ HB_OO_MTHD_PFUNCTION ], HB_OO_MSG_METHOD, NIL, ;
         aItem[ HB_OO_MTHD_SCOPE ], aItem[ HB_OO_MTHD_PERSISTENT ] )
   NEXT
   FOR EACH aItem IN ::aClsDatas
      __ClsAddMsg( hClass, aItem[ HB_OO_CLSD_SYMBOL ], HB_EnumIndex() + nClassBegin, HB_OO_MSG_CLASSPROPERTY, ;
         aItem[ HB_OO_CLSD_VALUE ], aItem[ HB_OO_CLSD_SCOPE ] )
   NEXT
   FOR EACH aItem IN ::aInlines
      __ClsAddMsg( hClass, aItem[ HB_OO_MTHD_SYMBOL ], aItem[ HB_OO_MTHD_PFUNCTION ], HB_OO_MSG_INLINE, NIL, ;
         aItem[ HB_OO_MTHD_SCOPE ], aItem[ HB_OO_MTHD_PERSISTENT ] )
   NEXT
   FOR EACH aItem IN ::aVirtuals
      __ClsAddMsg( hClass, aItem, HB_EnumIndex(), HB_OO_MSG_VIRTUAL )
   NEXT
   FOR EACH aItem IN ::aDelegates
      __ClsAddMsg( hClass, aItem[ HB_OO_MTHD_SYMBOL ], aItem[ HB_OO_MTHD_DELEGNAME ], HB_OO_MSG_DELEGATE, ;
         aItem[ HB_OO_MTHD_DELEGOBJ ], aItem[ HB_OO_MTHD_SCOPE ], aItem[ HB_OO_MTHD_PERSISTENT ] )
   NEXT
   FOR EACH aItem IN ::aFriends
      __ClsAddFriend( hClass, aItem )
   NEXT
   IF ::nOnError != NIL
      __ClsAddMsg( hClass, "__OnError", ::nOnError, HB_OO_MSG_ONERROR )
   ENDIF
   IF ::nDestructor != NIL
      __ClsAddMsg( hClass, "__Destructor", ::nDestructor, HB_OO_MSG_DESTRUCTOR )
   ENDIF

   RETURN

STATIC FUNCTION Instance()

   LOCAL Self := QSelf()

   RETURN __ClsInst( ::hClass )

/* The initial value of a typed variable without one. */
STATIC FUNCTION TypeInit( xInit, cType, lNoInit )

   IF ! lNoInit .AND. ValType( cType ) == "C" .AND. xInit == NIL
      IF Upper( Left( cType, 1 ) ) == "L"
         xInit := .F.
      ELSEIF Upper( Left( cType, 1 ) ) $ "NI"
         xInit := 0
      ENDIF
   ENDIF

   RETURN xInit

STATIC PROCEDURE AddData( cData, xInit, cType, nScope, lNoInit, lPersistent )

   LOCAL Self := QSelf()

   AAdd( ::aDatas, { cData, TypeInit( xInit, cType, lNoInit == .T. ), cType, nScope, lPersistent == .T. } )

   RETURN

STATIC PROCEDURE AddMultiData( cType, xInit, nScope, aData, lNoInit, lPersistent )

   LOCAL Self := QSelf()
   LOCAL cData

   FOR EACH cData IN aData
      IF ValType( cData ) != "C"
         EXIT
      ENDIF
      ::AddData( cData, xInit, cType, nScope, lNoInit, lPersistent )
   NEXT

   RETURN

STATIC PROCEDURE AddClassData( cData, xInit, cType, nScope, lNoInit )

   LOCAL Self := QSelf()

   AAdd( ::aClsDatas, { cData, TypeInit( xInit, cType, lNoInit == .T. ), cType, nScope } )

   RETURN

STATIC PROCEDURE AddMultiClsData( cType, xInit, nScope, aData, lNoInit )

   LOCAL Self := QSelf()
   LOCAL cData

   FOR EACH cData IN aData
      IF ValType( cData ) != "C"
         EXIT
      ENDIF
      ::AddClassData( cData, xInit, cType, nScope, lNoInit )
   NEXT

   RETURN

STATIC PROCEDURE AddInline( cMethod, bCode, nScope, lPersistent )

   LOCAL Self := QSelf()

   AAdd( ::aInlines, { cMethod, bCode, nScope, lPersistent == .T. } )

   RETURN

STATIC PROCEDURE AddMethod( cMethod, pFunc, nScope, lPersistent )

   LOCAL Self := QSelf()

   AAdd( ::aMethods, { cMethod, pFunc, nScope, lPersistent == .T. } )

   RETURN

STATIC PROCEDURE AddClsMethod( cMethod, pFunc, nScope )

   LOCAL Self := QSelf()

   AAdd( ::aClsMethods, { cMethod, pFunc, nScope } )

   RETURN

/* AddFriend(): a function, or the class function of a class, that may use
   every message of the class. */
STATIC PROCEDURE AddFriend( pFunc )

   LOCAL Self := QSelf()

   AAdd( ::aFriends, pFunc )

   RETURN

STATIC PROCEDURE AddVirtual( cMethod )

   LOCAL Self := QSelf()

   AAdd( ::aVirtuals, cMethod )

   RETURN

STATIC PROCEDURE AddDelegate( cMethod, cDelegate, cObject, nScope, lPersistent )

   LOCAL Self := QSelf()

   AAdd( ::aDelegates, { cMethod, cDelegate, nScope, lPersistent == .T., cObject } )

   RETURN

/* ModInline() and ModMethod() change a message of a made class. */
STATIC PROCEDURE ModInline( cMethod, bCode, nScope )

   LOCAL Self := QSelf()

   __ClsModMsg( ::hClass, cMethod, bCode, nScope )

   RETURN

STATIC PROCEDURE ModMethod( cMethod, pFunc, nScope )

   LOCAL Self := QSelf()

   __ClsModMsg( ::hClass, cMethod, pFunc, nScope )

   RETURN

STATIC PROCEDURE SetOnError( pFunc )

   LOCAL Self := QSelf()

   ::nOnError := pFunc

   RETURN

STATIC PROCEDURE SetDestructor( pFunc )

   LOCAL Self := QSelf()

   ::nDestructor := pFunc

   RETURN

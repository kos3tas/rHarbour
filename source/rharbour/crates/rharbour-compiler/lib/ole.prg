/*
 * ole.prg – OLE automation: the class win_oleAuto with
 * win_oleCreateObject() and win_oleGetActiveObject() of Harbour, the class
 * TOleAuto with CreateObject() and GetActiveObject() of xHarbour (part of
 * the rHarbour library).
 *
 * Written for rHarbour after the behaviour of hbwin (oleauto.prg,
 * olecore.c) and xHarbour (win32ole.prg, hbwinole.c). The work with
 * objects is in the VM (rharbour-vm/src/ole.rs).
 */
/*
 * SPDX-License-Identifier: GPL-2.0-or-later
 *
 * Parts of this file come from Harbour (contrib/hbwin/oleauto.prg) and
 * were changed for rHarbour in 2026:
 *
 * Copyright 2008, 2009 Mindaugas Kavaliauskas <dbtopas at dbtopas.lt>
 *
 * They keep the license of Harbour: the GNU GPL version 2 or any later
 * version, with the special exception of the Harbour Project. See the
 * files LICENSE, LICENSE-EXCEPTION and NOTICE.md.
 */

#include "hbclass.ch"
#include "common.ch"
#include "hboo.ch"
#include "error.ch"
#include "oleerr.ch"
#include "vt.ch"

/* How __TOleUse() uses a member. */
#define USE_METHOD   1
#define USE_GET      2
#define USE_PUT      4

/* ----- Harbour --------------------------------------------------------- */

CREATE CLASS win_oleAuto

   VAR __hObj
   VAR __hObjEnum
   VAR __hSink
   VAR __cargo

   METHOD __enumStart( enum, lDescend )
   METHOD __enumSkip( enum, lDescend )
   METHOD __enumStop()
   METHOD __OpIndex() OPERATOR "[]"

   ERROR HANDLER __OnError()

END CLASS

METHOD __enumStart( enum, lDescend ) CLASS win_oleAuto

   LOCAL oLoop := Self
   LOCAL hEnum := __oleEnumCreate( ::__hObj, lDescend )

   IF ! Empty( ::__hObjEnum )
      // A loop inside of a loop over the same object.
      oLoop := __objClone( Self )
   ENDIF
   oLoop:__hObjEnum := hEnum
   ( @enum ):__enumBase( oLoop )

   RETURN oLoop:__enumSkip( @enum, lDescend )

METHOD __enumSkip( enum, lDescend ) CLASS win_oleAuto

   LOCAL lContinue := .F.

   HB_SYMBOL_UNUSED( lDescend )
   ( @enum ):__enumValue( __oleEnumNext( ::__hObjEnum, @lContinue, ::classH ) )

   RETURN lContinue

METHOD __enumStop() CLASS win_oleAuto

   ::__hObjEnum := NIL

   RETURN NIL

METHOD __OpIndex() CLASS win_oleAuto
   RETURN __OleIndex()

METHOD __OnError() CLASS win_oleAuto
   RETURN __OleMessage()

FUNCTION win_oleCreateObject( cName, cInterface )
   RETURN OleWrap( __oleCreateObject( cName, cInterface ) )

FUNCTION win_oleGetActiveObject( cName, cInterface )
   RETURN OleWrap( __oleGetActiveObject( cName, cInterface ) )

STATIC FUNCTION OleWrap( hObj )

   LOCAL oOle

   IF ! Empty( hObj )
      oOle := win_oleAuto()
      oOle:__hObj := hObj
   ENDIF

   RETURN oOle

/* ----- xHarbour -------------------------------------------------------- */

FUNCTION CreateObject( cName, cLicense )

   IF ! "WINDOWS" $ Upper( Os() )
      RETURN NIL
   ENDIF

   RETURN TOleAuto():New( cName, , cLicense )

FUNCTION GetActiveObject( cName )

   IF ! "WINDOWS" $ Upper( Os() )
      RETURN NIL
   ENDIF

   RETURN TOleAuto():GetActiveObject( cName )

/* Stands for an argument left out. */
FUNCTION OleDefaultArg()
   RETURN VTWrapper():New( VT_ERROR, DISP_E_PARAMNOTFOUND )

/* A value of a chosen variant type. */
CREATE CLASS VTWrapper

   VAR vt
   VAR Value

   METHOD New( nType, xValue ) CONSTRUCTOR

END CLASS

METHOD New( nType, xValue ) CLASS VTWrapper

   ::vt    := nType
   ::Value := xValue

   RETURN Self

/* An array of elements of one type. */
CREATE CLASS VTArrayWrapper FROM VTWrapper

   METHOD AsArray( nIndex, xValue ) OPERATOR "[]"
   METHOD Enumerate( nStep ) OPERATOR "FOR EACH"

END CLASS

METHOD AsArray( nIndex, xValue ) CLASS VTArrayWrapper

   IF PCount() > 1
      ::Value[ nIndex ] := xValue
   ENDIF

   RETURN ::Value[ nIndex ]

METHOD Enumerate( nStep ) CLASS VTArrayWrapper
   RETURN iif( nStep == FOREACH_BEGIN, ::Value, Self )

CREATE CLASS TOleAuto

   VAR __hObj
   VAR cClassName
   VAR pOleEnumerator

   ACCESS hObj             INLINE __TOleAddress( ::__hObj )
   ASSIGN hObj( nAddress ) INLINE ::__hObj := __TOleHandle( nAddress ), nAddress

   METHOD New( uObj, cClass, cLicense ) CONSTRUCTOR
   METHOD GetActiveObject( cClass ) CONSTRUCTOR
   METHOD Release()

   METHOD Invoke()
   METHOD CallMethod()
   METHOD Get()
   METHOD GetProperty()
   METHOD Set()
   METHOD SetProperty()

   METHOD OleValue()
   METHOD _OleValue()
   METHOD OleNewEnumerator()

   METHOD OleCollection( xIndex, xValue ) OPERATOR "[]"
   METHOD OleEnumerate( nStep )           OPERATOR "FOR EACH"

   METHOD OleValuePlus( x )       OPERATOR "+"
   METHOD OleValueMinus( x )      OPERATOR "-"
   METHOD OleValueMultiply( x )   OPERATOR "*"
   METHOD OleValueDivide( x )     OPERATOR "/"
   METHOD OleValueModulus( x )    OPERATOR "%"
   METHOD OleValuePower( x )      OPERATOR "^"
   METHOD OleValueInc()           OPERATOR "++"
   METHOD OleValueDec()           OPERATOR "--"
   METHOD OleValueEqual( x )      OPERATOR "="
   METHOD OleValueExactEqual( x ) OPERATOR "=="
   METHOD OleValueNotEqual( x )   OPERATOR "!="

   METHOD OleCalc( cOperator, nSubCode, bCalc, xArg )

   ERROR HANDLER OnError()

END CLASS

METHOD New( uObj, cClass, cLicense ) CLASS TOleAuto

   IF ::__hObj != NIL
      // The object may have a method New() of its own.
      RETURN hb_ExecFromArray( Self, "_New", hb_AParams() )
   ENDIF

   IF ValType( uObj ) == "C"
      ::__hObj := __TOleCreate( uObj, , cLicense, .F. )
      IF OleError() != 0
         RETURN OleCreateError( hb_AParams() )
      ENDIF
      ::cClassName := uObj
   ELSEIF ValType( uObj ) $ "NP"
      ::__hObj := __TOleHandle( uObj )
      ::cClassName := iif( HB_ISSTRING( cClass ), cClass, LTrim( Str( OlePtr2Int( uObj ) ) ) )
   ELSE
      RETURN Throw( OleErrorNew( 0, "Invalid argument to constructor!", ProcName(), "TOleAuto", -1, hb_AParams() ) )
   ENDIF

   RETURN Self

METHOD GetActiveObject( cClass ) CLASS TOleAuto

   IF HB_ISSTRING( cClass )
      ::__hObj := __TOleCreate( cClass, , , .T. )
      IF OleError() != 0
         RETURN OleCreateError( { cClass } )
      ENDIF
      ::cClassName := cClass
   ELSE
      OleMessageBox( 0, "Invalid parameter type to constructor TOleAuto():GetActiveObject()!", "OLE Interface", 0 )
   ENDIF

   RETURN Self

/* The object ends now, not with the last variable. */
METHOD Release() CLASS TOleAuto

   ::__hObj := NIL

   RETURN NIL

/* These read the message and the arguments from this very call. */
METHOD Invoke() CLASS TOleAuto
   RETURN __TOleUse( USE_METHOD )

METHOD CallMethod() CLASS TOleAuto
   RETURN __TOleUse( USE_METHOD )

METHOD Get() CLASS TOleAuto
   RETURN __TOleUse( USE_GET )

METHOD GetProperty() CLASS TOleAuto
   RETURN __TOleUse( USE_GET )

METHOD Set() CLASS TOleAuto
   RETURN __TOleUse( USE_PUT )

METHOD SetProperty() CLASS TOleAuto
   RETURN __TOleUse( USE_PUT )

METHOD OleValue() CLASS TOleAuto
   RETURN __TOleValue()

METHOD _OleValue() CLASS TOleAuto
   RETURN __TOleValue()

METHOD OleNewEnumerator() CLASS TOleAuto
   RETURN __TOleEnumerator()

METHOD OnError() CLASS TOleAuto
   RETURN __TOleMessage()

METHOD OleCollection( xIndex, xValue ) CLASS TOleAuto

   LOCAL xRet

   IF PCount() == 1
      RETURN ::Item( xIndex )
   ENDIF

   IF HB_ISNUMERIC( xIndex ) .AND. xIndex < 0
      xIndex += ::Count + 1
   ENDIF

   TRY
      xRet := ::_Item( xIndex, xValue )
   CATCH
      xRet := ::SetItem( xIndex, xValue )
   END

   RETURN xRet

METHOD OleEnumerate( nStep ) CLASS TOleAuto

   SWITCH nStep
   CASE FOREACH_BEGIN
      ::pOleEnumerator := ::OleNewEnumerator()
      EXIT
   CASE FOREACH_ENUMERATE
      RETURN OleEnumerate_Enumerate( ::pOleEnumerator )
   CASE FOREACH_END
      OleEnumerate_End( ::pOleEnumerator )
      ::pOleEnumerator := NIL
      EXIT
   END

   RETURN Self

METHOD OleValuePlus( x ) CLASS TOleAuto
   RETURN ::OleCalc( "+", 1081, {|| ::OleValue + x }, x )

METHOD OleValueMinus( x ) CLASS TOleAuto
   RETURN ::OleCalc( "-", 1082, {|| ::OleValue - x }, x )

METHOD OleValueMultiply( x ) CLASS TOleAuto
   RETURN ::OleCalc( "*", 1083, {|| ::OleValue * x }, x )

METHOD OleValueDivide( x ) CLASS TOleAuto
   RETURN ::OleCalc( "/", 1084, {|| ::OleValue / x }, x )

METHOD OleValueModulus( x ) CLASS TOleAuto
   RETURN ::OleCalc( "%", 1085, {|| ::OleValue % x }, x )

METHOD OleValuePower( x ) CLASS TOleAuto
   RETURN ::OleCalc( "^", 1088, {|| ::OleValue ^ x }, x )

METHOD OleValueInc() CLASS TOleAuto

   ::OleCalc( "++", 1086, {|| ::OleValue := ::OleValue + 1 } )

   RETURN Self

METHOD OleValueDec() CLASS TOleAuto

   ::OleCalc( "--", 1087, {|| ::OleValue := ::OleValue - 1 } )

   RETURN Self

METHOD OleValueEqual( x ) CLASS TOleAuto
   RETURN ::OleCalc( "=", 1085, {|| ::OleValue == x }, x )

METHOD OleValueExactEqual( x ) CLASS TOleAuto
   RETURN ::OleCalc( "==", 1085, {|| ::OleValue == x }, x )

METHOD OleValueNotEqual( x ) CLASS TOleAuto
   RETURN ::OleCalc( "!=", 1085, {|| !( ::OleValue == x ) }, x )

/* An operator on the default property. */
METHOD OleCalc( cOperator, nSubCode, bCalc, xArg ) CLASS TOleAuto

   LOCAL xRet
   LOCAL aArgs := iif( PCount() > 3, { Self, xArg }, { Self } )

   TRY
      xRet := Eval( bCalc )
   CATCH
      xRet := Throw( OleErrorNew( EG_ARG, , cOperator, "BASE", nSubCode, aArgs ) )
   END

   RETURN xRet

STATIC FUNCTION OleCreateError( aArgs )

   LOCAL cText   := Ole2TxtError()
   LOCAL cSource := "TOleAuto"
   LOCAL cName   := ProcName( 1 )

   IF cText == "DISP_E_EXCEPTION"
      cText   := OleExceptionDescription()
      cSource := OleExceptionSource()
   ENDIF

   RETURN Throw( OleErrorNew( EG_OLEEXECPTION, cText, cName, cSource, -1, aArgs ) )

STATIC FUNCTION OleErrorNew( nGenCode, cText, cOperation, cSubSystem, nSubCode, aArgs )

   LOCAL oErr := ErrorNew()

   oErr:Args          := aArgs
   oErr:CanDefault    := .F.
   oErr:CanRetry      := .F.
   oErr:CanSubstitute := .T.
   oErr:GenCode       := nGenCode
   IF cText != NIL
      oErr:Description := cText
   ENDIF
   oErr:Operation     := cOperation
   oErr:Severity      := ES_ERROR
   oErr:SubCode       := nSubCode
   oErr:SubSystem     := cSubSystem

   RETURN oErr

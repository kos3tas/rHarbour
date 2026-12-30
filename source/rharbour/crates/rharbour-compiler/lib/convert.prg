/*
 * Conversion of values: CStr(), ValToPrg() and the ValTo*() functions of
 * xHarbour (behaviour of source/rtl/cstr.prg), the helpers that expressions
 * of hb_ValToExp() call, HB_DeserialNext() and __objGetValueDiff().
 */

#include "error.ch"
#include "hboo.ch"

#define CRLF  Chr( 13 ) + Chr( 10 )

/* A value as text: strings as they are, dates as YYYYMMDD, numbers with the
   spaces of Str(). */
FUNCTION CStr( xValue )

   SWITCH ValType( xValue )
   CASE "C"
   CASE "M" ; RETURN xValue
   CASE "D" ; RETURN DToS( xValue )
   CASE "T" ; RETURN TToS( xValue )
   CASE "L" ; RETURN iif( xValue, ".T.", ".F." )
   CASE "N" ; RETURN Str( xValue )
   CASE "A" ; RETURN "{ Array of " + LTrim( Str( Len( xValue ) ) ) + " Items }"
   CASE "H" ; RETURN "{ Hash of " + LTrim( Str( Len( xValue ) ) ) + " Items }"
   CASE "B" ; RETURN "{|| Block }"
   CASE "O" ; RETURN "{ " + xValue:ClassName() + " Object }"
   CASE "U" ; RETURN "NIL"
   ENDSWITCH

   RETURN "Type: " + ValType( xValue )

/* The way back from CStr(), the type is a letter of ValType(). */
FUNCTION CStrToVal( cText, cType )

   IF ! HB_ISSTRING( cText )
      RETURN Failure( "CSTRTOVAL", 3101, hb_langErrMsg( EG_ARG ), { cText, cType } )
   ENDIF
   SWITCH cType
   CASE "C" ; RETURN cText
   CASE "P" ; RETURN HexToNum( cText )
   CASE "D" ; RETURN TextToDate( cText )
   CASE "T" ; RETURN SToT( cText )
   CASE "L" ; RETURN SubStr( cText, 1, 1 ) $ "TY" .AND. ! cText == "" .OR. ;
                     SubStr( cText, 2, 1 ) $ "TY" .AND. Len( cText ) > 1
   CASE "N" ; RETURN Val( cText )
   CASE "U" ; RETURN NIL
   ENDSWITCH

   RETURN Failure( "CSTRTOVAL", 3101, hb_langErrMsg( EG_ARG ), { cText, cType } )

/* YYYYMMDD, or a date in the form of SET DATE. */
STATIC FUNCTION TextToDate( cText )

   IF IsDigit( SubStr( cText, 3, 1 ) ) .AND. IsDigit( SubStr( cText, 5, 1 ) )
      RETURN SToD( cText )
   ENDIF

   RETURN CToD( cText )

STATIC FUNCTION Failure( cOperation, nSubCode, cDescription, aArgs )

   RETURN Throw( ErrorNew( cOperation, 0, nSubCode, ProcName( 1 ), cDescription, aArgs ) )

/* A string as a literal of the source text. */
FUNCTION StringToLiteral( cText )

   LOCAL lDouble := '"' $ cText
   LOCAL lSingle := "'" $ cText

   IF Chr( 10 ) $ cText .OR. Chr( 13 ) $ cText .OR. ;
      ( lDouble .AND. lSingle .AND. ( "[" $ cText .OR. "]" $ cText ) )
      cText := StrTran( cText, '"', '\"' )
      cText := StrTran( cText, Chr( 10 ), "\n" )
      cText := StrTran( cText, Chr( 13 ), "\r" )
      RETURN 'E"' + cText + '"'
   ENDIF

   RETURN iif( ! lDouble, '"' + cText + '"', ;
          iif( ! lSingle, "'" + cText + "'", "[" + cText + "]" ) )

STATIC FUNCTION Index( cName, n )
   RETURN cName + "[" + LTrim( Str( n ) ) + "]"

/* The name of a container that was already written, NIL for a new one,
   which is added to the list. */
STATIC FUNCTION KnownAs( hNames, xValue, cName )

   LOCAL nId := __vmItemID( xValue )

   IF nId $ hNames
      RETURN hNames[ nId ]
   ENDIF
   hNames[ nId ] := cName

   RETURN NIL

/* Source lines that build the value. */
FUNCTION ValToPrg( xValue, cName, nPad, hNames )

   LOCAL cText, cKnown, xItem, n, aData

   SWITCH ValType( xValue )
   CASE "C"
   CASE "M" ; RETURN StringToLiteral( xValue )
   CASE "D" ; RETURN "sToD( '" + DToS( xValue ) + "' )"
   CASE "T" ; RETURN TToC( xValue )
   CASE "L" ; RETURN iif( xValue, ".T.", ".F." )
   CASE "N" ; RETURN Str( xValue )
   CASE "B" ; RETURN ValToPrgExp( xValue )
   CASE "U" ; RETURN "NIL"
   CASE "H" ; RETURN HashToPrg( xValue, {| x | ValToPrg( x ) } )
   CASE "A"
   CASE "O"
      cText := ""
      IF cName == NIL
         cName := "M->__ValToPrg_" + iif( HB_ISARRAY( xValue ), "Array", "Object" )
         cText := cName + " := "
         nPad := 0
      ENDIF
      IF ! HB_ISHASH( hNames )
         hNames := { => }
      ENDIF
      IF ! ( cKnown := KnownAs( hNames, xValue, cName ) ) == NIL
         RETURN cKnown + " /* Cyclic */"
      ENDIF
      nPad += 3
      IF HB_ISARRAY( xValue )
         cText += "Array(" + LTrim( Str( Len( xValue ) ) ) + ")" + CRLF
         n := 0
         FOR EACH xItem IN xValue
            n++
            cText += Space( nPad ) + Index( cName, n ) + " := " + ;
               ValToPrg( xItem, Index( cName, n ), nPad, hNames ) + CRLF
         NEXT
      ELSE
         cText += xValue:ClassName() + "():New()" + CRLF
         FOR EACH aData IN __objGetValueDiff( xValue )
            cText += Space( nPad ) + cName + ":" + aData[ 1 ] + " := " + ;
               ValToPrg( aData[ 2 ], cName + ":" + aData[ 1 ], nPad, hNames ) + CRLF
         NEXT
      ENDIF
      RETURN cText
   ENDSWITCH

   RETURN Failure( "VALTOPRG", 3103, "Unsupported type", { xValue } )

STATIC FUNCTION HashToPrg( hValue, bWrite )

   LOCAL cText := "", n

   IF Len( hValue ) == 0
      RETURN "Hash()"
   ENDIF
   FOR n := 1 TO Len( hValue )
      cText += iif( n == 1, "", ", " ) + Eval( bWrite, HGetKeyAt( hValue, n ) ) + ;
         " => " + Eval( bWrite, HGetValueAt( hValue, n ) )
   NEXT

   RETURN "{ " + cText + " }"

/* One expression that builds the value; lBinary writes strings as
   Chr() + Chr(). */
FUNCTION ValToPrgExp( xValue, cName, hNames, lBinary )

   LOCAL cText, cKnown, xItem, n, aData

   SWITCH ValType( xValue )
   CASE "C"
   CASE "M"
      IF Len( xValue ) == 0
         RETURN '""'
      ELSEIF ! lBinary == .T.
         RETURN StringToLiteral( xValue )
      ENDIF
      cText := ""
      FOR n := 1 TO Len( xValue )
         cText += iif( n == 1, " Chr(", " + Chr(" ) + Str( Asc( SubStr( xValue, n, 1 ) ), 3 ) + ")"
      NEXT
      RETURN cText
   CASE "D" ; RETURN "sToD( '" + DToS( xValue ) + "' )"
   CASE "T" ; RETURN TToC( xValue )
   CASE "L" ; RETURN iif( xValue, ".T.", ".F." )
   CASE "N" ; RETURN LTrim( Str( xValue ) )
   CASE "B" ; RETURN "{|| Alert( 'Non Persistentable Block.' ) }"
   CASE "U" ; RETURN "NIL"
   CASE "H" ; RETURN HashToPrg( xValue, {| x | ValToPrgExp( x, cName, hNames, lBinary ) } )
   CASE "A"
   CASE "O"
      IF cName == NIL
         cName := "M->__ValToPrgExp_" + iif( HB_ISARRAY( xValue ), "Array", "Object" )
      ENDIF
      IF ! HB_ISHASH( hNames )
         hNames := { => }
      ENDIF
      IF ! ( cKnown := KnownAs( hNames, xValue, cName ) ) == NIL
         RETURN cKnown
      ENDIF
      cText := "( " + cName + " := "
      IF HB_ISARRAY( xValue )
         cText += "Array(" + LTrim( Str( Len( xValue ) ) ) + "), "
         n := 0
         FOR EACH xItem IN xValue
            n++
            cText += Index( cName, n ) + " := " + ;
               ValToPrgExp( xItem, Index( cName, n ), hNames, lBinary ) + ", "
         NEXT
      ELSE
         cText += "__ClsInstName( '" + xValue:ClassName() + "' ), "
         FOR EACH aData IN __objGetValueDiff( xValue )
            cText += cName + ":" + aData[ 1 ] + " := " + ;
               ValToPrgExp( aData[ 2 ], cName + ":" + aData[ 1 ], hNames, lBinary ) + ", "
         NEXT
      ENDIF
      RETURN cText + cName + " )"
   ENDSWITCH

   RETURN Failure( "VALTOPRG", 3103, "Unsupported type", { xValue } )

FUNCTION PrgExpToVal( cText )
   RETURN &( cText )

FUNCTION ValToArray( xValue )
   RETURN iif( HB_ISARRAY( xValue ), xValue, { xValue } )

FUNCTION ValToBlock( xValue )
   RETURN iif( HB_ISBLOCK( xValue ), xValue, {|| xValue } )

FUNCTION ValToCharacter( xValue )
   RETURN iif( HB_ISSTRING( xValue ), xValue, LTrim( CStr( xValue ) ) )

/* A number is days after 1900-01-01. */
FUNCTION ValToDate( xValue )

   SWITCH ValType( xValue )
   CASE "B" ; RETURN ValToDate( Eval( xValue ) )
   CASE "C"
   CASE "M" ; RETURN TextToDate( xValue )
   CASE "D"
   CASE "T" ; RETURN xValue
   CASE "N" ; RETURN SToD( "19000101" ) + xValue
   ENDSWITCH

   RETURN SToD( "" )

FUNCTION ValToHash( xValue )
   RETURN iif( HB_ISHASH( xValue ), xValue, { ValToCharacter( xValue ) => xValue } )

FUNCTION ValToLogical( xValue )

   LOCAL cText

   SWITCH ValType( xValue )
   CASE "L" ; RETURN xValue
   CASE "U" ; RETURN .F.
   CASE "B" ; RETURN ValToLogical( Eval( xValue ) )
   CASE "C"
   CASE "M"
      cText := Upper( iif( Len( xValue ) == 1, "." + xValue + ".", Left( xValue, 3 ) ) )
      IF cText == ".T." .OR. cText == ".Y."
         RETURN .T.
      ELSEIF cText == ".F." .OR. cText == ".N."
         RETURN .F.
      ENDIF
      EXIT
   ENDSWITCH

   RETURN ! Empty( xValue )

FUNCTION ValToNumber( xValue )

   SWITCH ValType( xValue )
   CASE "A"
   CASE "H" ; RETURN Len( xValue )
   CASE "B" ; RETURN ValToNumber( Eval( xValue ) )
   CASE "C"
   CASE "M" ; RETURN Val( xValue )
   CASE "D"
   CASE "T" ; RETURN xValue - SToD( "19000101" )
   CASE "L" ; RETURN iif( xValue, 1, 0 )
   CASE "N" ; RETURN xValue
   CASE "O" ; RETURN xValue:ClassH
   ENDSWITCH

   RETURN 0

FUNCTION ValToType( xValue, cType )

   SWITCH cType
   CASE "A" ; RETURN ValToArray( xValue )
   CASE "B" ; RETURN ValToBlock( xValue )
   CASE "C" ; RETURN ValToCharacter( xValue )
   CASE "D" ; RETURN ValToDate( xValue )
   CASE "H" ; RETURN ValToHash( xValue )
   CASE "L" ; RETURN ValToLogical( xValue )
   CASE "N"
   CASE "P" ; RETURN ValToNumber( xValue )
   CASE "U" ; RETURN NIL
   ENDSWITCH

   RETURN Failure( "VALTOTYPE", 3103, "Unsupported type", { xValue } )

/* A new object of the class without calling its constructor; NIL when
   there is no such class. */
FUNCTION __ClsInstName( cClass )

   LOCAL hClass := __ClsGetHandleFromName( cClass )

   RETURN iif( hClass == 0, NIL, __ClsInst( hClass ) )

/* { { cName, xValue }, ... } of the exported variables that differ from
   oBase, by default a new object of the class. */
FUNCTION __objGetValueDiff( oObject, oBase, nScope )

   LOCAL aValue, aResult := {}, n := 0, aBase

   IF ! HB_ISOBJECT( oObject ) .OR. ;
      ( ! oBase == NIL .AND. ! oObject:ClassH == oBase:ClassH )
      __errRT_BASE( EG_ARG, 3101, NIL, ProcName( 0 ) )
   ENDIF
   IF oBase == NIL
      oBase := __ClsInst( oObject:ClassH )
   ENDIF
   IF nScope == NIL
      nScope := HB_OO_CLSTP_EXPORTED + HB_OO_CLSTP_PUBLISHED
   ENDIF

   aBase := __objGetValueList( oBase, NIL, nScope )
   FOR EACH aValue IN __objGetValueList( oObject, NIL, nScope )
      n++
      IF ! ValType( aValue[ 2 ] ) == ValType( aBase[ n ][ 2 ] ) .OR. ! aValue[ 2 ] == aBase[ n ][ 2 ]
         AAdd( aResult, aValue )
      ENDIF
   NEXT

   RETURN aResult

/* The element of xValue the indexes of aPath lead to. */
STATIC FUNCTION Reach( xValue, aPath )

   LOCAL xStep

   IF HB_ISARRAY( aPath )
      FOR EACH xStep IN aPath
         xValue := xValue[ xStep ]
      NEXT
   ENDIF

   RETURN xValue

STATIC PROCEDURE Place( xValue, aPath, xItem )

   xValue := Reach( xValue, ASize( AClone( aPath ), Len( aPath ) - 1 ) )
   xValue[ ATail( aPath ) ] := xItem

   RETURN

/* Puts back references: { { aPath, aSource }, ... }, aSource NIL is the
   whole value. */
FUNCTION __itemSetRef( xValue, aRefs )

   LOCAL aRef

   FOR EACH aRef IN aRefs
      Place( xValue, aRef[ 1 ], Reach( xValue, aRef[ 2 ] ) )
   NEXT

   RETURN xValue

/* Makes objects of arrays { { cName, xValue }, ... }: { { cClass, aPath },
   ... }, inner objects first. */
FUNCTION __itemSetObj( xValue, aObjects )

   LOCAL aItem, oNew, aData, lScope

   FOR EACH aItem IN aObjects
      oNew := __ClsInstName( aItem[ 1 ] )
      IF oNew == NIL
         LOOP
      ENDIF
      lScope := __SetClassScope( .F. )
      FOR EACH aData IN Reach( xValue, aItem[ 2 ] )
         __objSendMsg( oNew, "_" + aData[ 1 ], aData[ 2 ] )
      NEXT
      __SetClassScope( lScope )
      IF aItem[ 2 ] == NIL
         xValue := oNew
      ELSE
         Place( xValue, aItem[ 2 ], oNew )
      ENDIF
   NEXT

   RETURN xValue

/* The next value of data made by HB_DeserialBegin(), NIL at the end. */
FUNCTION HB_DeserialNext( cData, nMaxLen )

   LOCAL nPos := HB_GetLen8( cData ), xValue, cRest

   IF nPos < 1 .OR. nPos > Len( cData )
      RETURN NIL
   ENDIF
   cRest := SubStr( cData, nPos )
   IF ! ( xValue := hb_Deserialize( cRest, nMaxLen ) ) == NIL
      HB_CreateLen8( @cData, nPos + HB_SerialNext( cRest ) )
   ENDIF

   RETURN xValue

/* Alert() of Harbour that takes any value; an array gives one line for each
   element. There is no time limit, so the fourth argument is not used. */
FUNCTION hb_Alert( xMessage, aOptions, cColor )

   LOCAL cMessage := "", xItem

   IF PCount() == 0
      RETURN NIL
   ENDIF
   IF HB_ISARRAY( xMessage )
      FOR EACH xItem IN xMessage
         cMessage += iif( HB_EnumIndex() == 1, "", ";" ) + hb_CStr( xItem )
      NEXT
   ELSEIF HB_ISSTRING( xMessage )
      cMessage := xMessage
   ELSE
      cMessage := hb_CStr( xMessage )
   ENDIF

   RETURN Alert( cMessage, aOptions, cColor )

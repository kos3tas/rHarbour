// hb_langSelect(): names of days and months, messages and errors in the
// selected language and code page. The texts are those of Harbour, the IDs
// are as in xHarbour.

#include "error.ch"
#include "hblang.ch"
#include "set.ch"

REQUEST HB_LANG_CS, HB_LANG_SK, HB_CODEPAGE_CS852

PROCEDURE Main()

   LOCAL d := hb_SToD( "20260605" ), c, cOld

   ? hb_langSelect(), CDoW( d ), CMonth( d ), hb_langName()

   // In the default code page the texts are in UTF-8 as the source is.
   ? hb_langSelect( "cs" ), hb_langSelect(), CDoW( d ), CMonth( d ), hb_langName()
   ? DMY( d, .T. ), MDY( d ), NToCDoW( 4 ), NToCMonth( 12 ), hb_CDay( 7 )
   ? CDoW( hb_SToD( "" ) ) == "", CMonth( hb_SToD( "" ) ) == "", NToCMonth( 13 ) == ""

   // A code page of the program.
   hb_cdpSelect( "CS852" )
   hb_langSelect( "cs" )
   Show( CMonth( d ) )
   Show( hb_langName() )
   ? hb_StrToHex( CMonth( d ) ), CToMonth( Upper( CMonth( d ) ) ), CToDoW( Left( NToCDoW( 5 ), 2 ) ), hb_langMessage( 4 )

   // IDs with a code page, small and capital letters.
   FOR EACH c IN { "CS852", "cswin", "sk", "SK-sk", "DE", "RU866", "HR646", "pt_BR", "en" }
      cOld := hb_langSelect( c )
      ? PadR( c, 6 ), PadR( cOld, 6 ), hb_StrToHex( CMonth( hb_SToD( "20260301" ) ) ), hb_langMessage( 4 )
   NEXT
   ? hb_langSelect( "cs", "CSWIN" ), hb_langSelect(), hb_StrToHex( CMonth( d ) )
   cOld := hb_langSelect( "EN" )
   hb_langSelect( cOld )
   ? hb_langSelect(), hb_StrToHex( CMonth( d ) )
   ? Set( _SET_LANGUAGE, "sk" ), Set( _SET_LANGUAGE )

   // Answers and messages.
   Show( NationMsg( 2 ) )
   Show( NationMsg( 9 ) )
   ? NationMsg( 12 ), IsAffirm( "ano" ), IsAffirm( "Yes" ), IsNegative( "n" ), IsAffirm( "" )
   ? hb_langMessage( HB_LANG_ITEM_BASE_TEXT ), hb_langMessage( HB_LANG_ITEM_BASE_MONTH + 5, "cs" ), "[" + hb_langMessage( 200 ) + "]"

   // Errors.
   hb_langSelect( "CS852" )
   Failure( {|| d + "x" } )
   Failure( {|| { 1 }[ d ] } )
   Failure( {|| c := { 1 }, c[ 9 ] } )
   Failure( {|| &( "NoSuchFunction()" ) } )
   Failure( {|| DbUseArea( .T., , "no_such_table" ) } )
   Failure( {|| hb_langSelect( "xx" ) } )
   Failure( {|| hb_langSelect( "cs", "XX852" ) } )
   Failure( {|| CStrToVal( 1, "C" ) } )
   ? hb_langSelect(), hb_langName( "xx" )
   FOR EACH c IN { EG_SHARED, EG_UNLOCKED, EG_READONLY, EG_APPENDLOCK, EG_LOCK }
      Show( hb_langErrMsg( c ) )
   NEXT
   c := ErrorNew()
   c:genCode := EG_OPEN
   Show( c:description )

   RETURN

STATIC PROCEDURE Failure( bCode )

   LOCAL oError

   BEGIN SEQUENCE WITH {| e | Break( e ) }
      Eval( bCode )
   RECOVER USING oError
      Show( oError:subSystem + "/" + hb_ntos( oError:subCode ) + " " + oError:description + ": " + oError:operation )
   END SEQUENCE

   RETURN

STATIC PROCEDURE Show( cText )
   ? hb_StrToUTF8( cText )
   RETURN

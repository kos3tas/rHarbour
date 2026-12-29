// Functions of system libraries: hb_DynCall() of Harbour, DllCall() of
// xHarbour and the commands of hbdll.ch. The same on every system.
#include "hbdyn.ch"
#include "hbdll.ch"

#ifdef __PLATFORM__WINDOWS
   #define LIBC "msvcrt.dll"
   #define LIBM "msvcrt.dll"
   IMPORT Length( c ) FROM strlen OF "msvcrt.dll"
   DECLARE double sqrt IN "msvcrt.dll" double x
   DLL FUNCTION Compare( cOne AS LPSTR, cTwo AS LPSTR ) AS LONG PASCAL FROM "strcmp" LIB "msvcrt.dll"
#else
   #ifdef __PLATFORM__DARWIN
      #define LIBC "libSystem.B.dylib"
      #define LIBM "libSystem.B.dylib"
      IMPORT Length( c ) FROM strlen OF "libSystem.B.dylib"
      DECLARE double sqrt IN "libSystem.B.dylib" double x
      DLL FUNCTION Compare( cOne AS LPSTR, cTwo AS LPSTR ) AS LONG PASCAL FROM "strcmp" LIB "libSystem.B.dylib"
   #else
      #define LIBC "libc.so.6"
      #define LIBM "libm.so.6"
      IMPORT Length( c ) FROM strlen OF "libc.so.6"
      DECLARE double sqrt IN "libm.so.6" double x
      DLL FUNCTION Compare( cOne AS LPSTR, cTwo AS LPSTR ) AS LONG PASCAL FROM "strcmp" LIB "libc.so.6"
   #endif
#endif

PROCEDURE Main()

   LOCAL hLib, pCall, cText, cCopy, oErr

   // Harbour
   ? hb_DynCall( { "abs", LIBC, HB_DYN_CTYPE_INT }, -42 )
   ? hb_DynCall( { "strlen", LIBC, HB_DYN_CTYPE_LONG }, "text" )
   ? hb_DynCall( { "pow", LIBM, HB_DYN_CTYPE_DOUBLE }, 2.0, 10.0 )
   cText := Space( 8 )
   hb_DynCall( { "strcpy", LIBC }, @cText, "abc" )
   ? Len( cText ), Left( cText, 3 ), Asc( SubStr( cText, 4, 1 ) )
   ? ValType( hb_DynCall( { "no_such_function", LIBC } ) )
   hLib := hb_libLoad( LIBC )
   ? ValType( hLib ), Empty( hLib ), HB_ISPOINTER( hLib )
   ? hb_DynCall( { "strlen", hLib, HB_DYN_CTYPE_INT }, "from a handle" )
   ? hb_libFree( hLib ), hb_libFree( hLib )
   ? Empty( hb_libLoad( "no-such-library.xyz" ) )

   // xHarbour
   hLib := LoadLibrary( LIBC )
   ? Empty( GetProcAddress( hLib, "strlen" ) ), Empty( GetProcAddress( hLib, "no_such_function" ) )
   ? DllCall( hLib, , "abs", -7 ), DllCall( LIBC, DC_CALL_CDECL, "abs", -8 )
   ? DllCall( LIBM, DC_CALL_CDECL + DC_RETVAL_MATH8, "pow", 2.0, 0.5 )
   // A string passed by value is changed in place, in all its copies.
   cText := PadR( "ab" + Chr( 0 ), 6 )
   cCopy := cText
   DllCall( hLib, DC_CALL_CDECL, "strcat", cText, "cd" )
   ? Left( cText, 4 ), Left( cCopy, 4 )
   pCall := DllPrepareCall( LIBC, DC_CALL_CDECL, "strlen" )
   ? DllExecuteCall( pCall, "one" ), DllExecuteCall( pCall, "three" )
   ? FreeLibrary( hLib ), Empty( hLib )

   BEGIN SEQUENCE WITH {| o | Break( o ) }
      DllPrepareCall( LIBC, , "no_such_function" )
   RECOVER USING oErr
      ? oErr:SubSystem, oErr:SubCode, oErr:Description
   END SEQUENCE

   // hbdll.ch
   ? Length( "commands" ), sqrt( 16.0 ), Compare( "same", "same" )

#ifndef __PLATFORM__WINDOWS
   IF CreateObject( "Excel.Application" ) != NIL .OR. win_oleCreateObject( "Excel.Application" ) != NIL
      ? "OLE only on Windows"
   ENDIF
#endif

   RETURN

// Functions of libraries (DLL) declared as functions of the program
#ifndef __DLL_CH
#define __DLL_CH

#include "hbdll.h"

// IMPORT [STATIC] [flags] [type] Name( [[type] parameter, ...] ) FROM
//    library [EXPORTED AS name], or FROM name OF library
#xcommand IMPORT [<sta: STATIC>] [<conv: 0x0000, 0x0001, 0x0010, 0x0020, 0x0100, 0x0200>] ;
      <func>( [<p1> [, <pN>]] ) FROM <!real!> OF <(lib)> => ;
      [<sta>] FUNCTION <func>( [<p1>] [, <pN>] ) ;;
         STATIC pCall ;;
         RETURN __DllDeclared( @pCall, <(lib)>, DC_CALL_STD + ( 0 [+ <conv>] ), #<real> )

#xcommand IMPORT [<sta: STATIC>] [<conv: 0x0000, 0x0001, 0x0010, 0x0020, 0x0100, 0x0200>] ;
      <func>( [<p1> [, <pN>]] ) FROM <(lib)> [EXPORTED AS <!real!>] => ;
      [<sta>] FUNCTION <func>( [<p1>] [, <pN>] ) ;;
         STATIC pCall ;;
         RETURN __DllDeclared( @pCall, <(lib)>, DC_CALL_STD + ( 0 [+ <conv>] ), __DllName( #<func> [, #<real>] ) )

#xcommand IMPORT [<sta: STATIC>] [<conv: 0x0000, 0x0001, 0x0010, 0x0020, 0x0100, 0x0200>] ;
      <type> <func>( [0] [<t1> <p1> [, <tN> <pN>]] ) FROM <!real!> OF <(lib)> => ;
      [<sta>] FUNCTION <func>( [<p1>] [, <pN>] ) ;;
         STATIC pCall ;;
         RETURN __DllDeclared( @pCall, <(lib)>, DC_CALL_STD + ( 0 [+ <conv>] ) + __DllResult( #<type> ), #<real> )

#xcommand IMPORT [<sta: STATIC>] [<conv: 0x0000, 0x0001, 0x0010, 0x0020, 0x0100, 0x0200>] ;
      <type> <func>( [0] [<t1> <p1> [, <tN> <pN>]] ) FROM <(lib)> [EXPORTED AS <!real!>] => ;
      [<sta>] FUNCTION <func>( [<p1>] [, <pN>] ) ;;
         STATIC pCall ;;
         RETURN __DllDeclared( @pCall, <(lib)>, DC_CALL_STD + ( 0 [+ <conv>] ) + __DllResult( #<type> ), __DllName( #<func> [, #<real>] ) )

// FoxPro: DECLARE type Name IN library [AS alias] [type [@] [parameter], ...]
#xcommand DECLARE <!type!> <!func!> IN <(lib)> [AS <(real)>] ;
      [<t1> [@] [<p1>] [, <tN> [@] [<pN>]]] => ;
      FUNCTION <func>( ... ) ;;
         STATIC pCall ;;
         RETURN __DllDeclared( @pCall, <(lib)>, DC_CALL_STD + __DllResult( #<type> ), __DllName( #<func> [, <(real)>] ) )

// FiveWin: DLL [STATIC] FUNCTION Name( parameter AS type, ... ) AS type
//    [PASCAL] [FROM name] LIB library
#xcommand DLL [<sta: STATIC>] FUNCTION <func>( [<p1> AS <t1>] [, <pN> AS <tN>] ) ;
      AS <type> [<pas: PASCAL>] [FROM <real>] LIB <(lib)> => ;
      [<sta>] FUNCTION <func>( [<p1>] [, <pN>] ) ;;
         STATIC pCall ;;
         RETURN __DllDeclared( @pCall, <(lib)>, DC_CALL_STD + __DllResult( #<type> ), __DllName( #<func> [, <(real)>] ) )

#xcommand DLL32 [<sta: STATIC>] FUNCTION <func>( [<p1> AS <t1>] [, <pN> AS <tN>] ) ;
      AS <type> [<pas: PASCAL>] [FROM <real>] LIB <(lib)> => ;
      [<sta>] FUNCTION <func>( [<p1>] [, <pN>] ) ;;
         STATIC pCall ;;
         RETURN __DllDeclared( @pCall, <(lib)>, DC_CALL_STD + __DllResult( #<type> ), __DllName( #<func> [, <(real)>] ) )

#endif

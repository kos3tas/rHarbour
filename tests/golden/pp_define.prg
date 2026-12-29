// Preprocessor: #define, conditional compilation and predefined names.

#define GREETING      "Hello"
#define TWICE( x )    ( ( x ) * 2 )
#define ADD( a, b )   ( a + b )
#define EMPTY

PROCEDURE Main()

   ? GREETING, TWICE( 3 ), ADD( 1, TWICE( 2 ) )
   ? "empty:", "[" + "" EMPTY + "]"
#ifdef __XHARBOUR__
   ? "xHarbour", __XHARBOUR__ > 0
#else
   ? "neither"
#endif
#ifndef UNDEFINED_NAME
   ? "not defined"
#endif
#if defined( __XHARBOUR__ ) .AND. __XHARBOUR__ >= 0x0100
   ? "version ok"
#elif 1
   ? "elif"
#else
   ? "else"
#endif
#define LEVEL 2
#if LEVEL == 1
   ? "one"
#elif LEVEL == 2
   ? "two"
#elif LEVEL == 2
   ? "two again"
#else
   ? "other"
#endif
#undef LEVEL
#ifdef LEVEL
   ? "still defined"
#else
   ? "undefined"
#endif
#if 0
   this is not compiled at all ( )
#  if 1
   nor this
#  endif
#endif
   ? ProcLine()

   RETURN

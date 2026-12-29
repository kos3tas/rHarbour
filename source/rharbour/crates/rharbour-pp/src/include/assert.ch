// ASSERT( <condition> [, <message>] ): says where a condition is not true
// and ends the program; nothing with NDEBUG.

#ifndef HB_ASSERT_CH_
#define HB_ASSERT_CH_

#define _ASSERT_DEFINED

#ifdef NDEBUG
   #command ASSERT( <x> [, <msg>] ) =>
#else
   #command ASSERT( <x> [, <msg>] ) => ;
      IF ! ( <x> ) ; ;
         OutStd( hb_eol() + ProcName() + "(" + LTrim( Str( ProcLine() ) ) + ")  Assertion failed: " + ;
            iif( <.msg.>, <msg>, <"x"> ) ) ; ;
         QUIT ; ;
      END
#endif

#endif

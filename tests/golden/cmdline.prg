// rharbour-test: args -- one "two" //LEVEL:7 /x //quiet
// The command line: parameters of Main(), HB_Arg*(), hb_DirBase().
PROCEDURE Main( cFirst, cSecond, cThird, cFourth )
   LOCAL i

   ? PCount(), cFirst, cSecond, cThird, cFourth
   FOR i := 1 TO hb_argc()
      ? i, "[" + hb_argv( i ) + "]"
   NEXT
   ? "[" + hb_argv( 99 ) + "]", "[" + hb_argv( -1 ) + "]", "[" + hb_argv() + "]"
   ? hb_argcheck( "LEVEL" ), hb_argcheck( "level" ), hb_argcheck( "x" ), hb_argcheck()
   ? hb_argstring( "LEVEL" ), "[" + hb_argstring( "QUIET" ) + "]", hb_argstring( "NONE" ), "[" + hb_argstring() + "]"
   ? DosParam()
   // The program is not started from its own folder.
   ? File( "cmdline.prg" ), File( hb_DirBase() + "cmdline.prg" )
   ? hb_ProgName() == hb_DirBase() + "cmdline.prg"
   RETURN

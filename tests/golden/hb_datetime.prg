// Date and time functions of Harbour, and AmPm() and its family.
PROCEDURE Main()
   LOCAL t, x, y, c, f
   SET DATE FORMAT TO "dd.mm.yyyy"
   t := hb_DateTime( 2026, 12, 28, 14, 5, 7, 89 )
   Show( t )
   Show( hb_Date( 2026, 2, 30 ) )
   Show( hb_Date( 2024, 2, 29 ) )
   Show( hb_DToC( t ) )
   Show( hb_DToC( t, "yyyy/mm/dd" ) )
   Show( hb_DToC( hb_SToD( "" ), "yyyy-mm-dd" ) )
   Show( hb_CToD( "12/31/99", "mm/dd/yy" ) )
   Show( hb_CToD( "31.12.2020" ) )
   FOR EACH c IN { "20210103", "20210104", "20261228", "20270101", "19000101", "" }
      x := y := NIL
      Show( { hb_Week( hb_SToD( c ), @x, @y ), x, y } )
   NEXT
   FOR x := 0 TO 8 ; Show( hb_CDay( x ) ) ; NEXT
   Show( hb_DToT( hb_SToD( "20260101" ), "12:30" ) )
   Show( hb_DToT( hb_SToD( "20260101" ), 3600.5 ) )
   Show( hb_DToT( t, -5 ) )
   Show( hb_DToT( t ) )
   Show( hb_DToT( t, "xx" ) )
   x := NIL
   Show( { hb_TToD( t, @x ), x } )
   Show( { hb_TToD( t, @x, "" ), x } )
   Show( { hb_TToD( t, @x, "hh:mm pm" ), x } )
   FOR EACH f IN { "hh:mm:ss.fff", "h:m:s.f", "hhh:mmm:sss", "hh:mm:ss.ffff", "hh:mm:ss.ff", "hh:mm pp", "hh.mm.ss p", "h:mm pm x", "PMhh", "", "hh hh mm mm", "ffffff", "hhmmss.fffpmpm12", "ppp" }
      FOR EACH x IN { t, hb_SToT( "20260101" ), hb_SToT( "20260101093003996" ), hb_SToT( "120000" ), hb_SToT( "235959999" ) }
         P( f + "=>" + hb_TToC( x, , f ) + "|" + hb_TToC( x, "yyyy-mm-dd", f ) + "|" + hb_TToC( x, "", f ) + "|" )
      NEXT
   NEXT
   Show( hb_TToC( t ) )
   FOR EACH c IN { "28.12.2026 14:05:07.089", "28.12.2026", "28.12.2026  9", "1.2.26 3:4:5.6", "14:05", "", "28.12.2026 25:00" }
      Show( hb_CToT( c ) )
      Show( hb_CToT( c, "dd.mm.yy", "hh:mm" ) )
      Show( hb_CToT( c, , "ss:mm:hh" ) )
   NEXT
   FOR EACH c IN { "28.12.2026 2:05 pm", "28.12.2026 12:05 am", "28.12.2026 12:05 pm", "28.12.2026 0:05 am", "28.12.2026 2:05", "28.12.2026 pm 2:05" }
      Show( hb_CToT( c, , "hh:mm pm" ) )
      Show( hb_CToT( c, , "pm hh:mm" ) )
      Show( hb_CToT( c, , "hh:mm:ss.fff p" ) )
   NEXT
   Show( hb_CToT( "28.12.2026 1:2:3.45678" ) )
   Show( hb_TToS( t ) )
   Show( hb_TToS( hb_SToT( "" ) ) )
   FOR EACH c IN { "20261228140507089", "20261228", "202612281", "2026122814", "20261228140", "1405", "14050", "1405078", "140507891", "", "x", " 20261228", "2026122814050", "202612281405078", "2026122899" }
      Show( hb_SToT( c ) )
   NEXT
   FOR EACH c IN { "", "20260101", "1200", "20260101120000100", "20260101120000", "000001", "20260101000000001", "20260101103000", "20260101001000", "100000" }
      Show( hb_TSToStr( hb_SToT( c ) ) )
      Show( hb_TSToStr( hb_SToT( c ), .T. ) )
   NEXT
   FOR EACH c IN { "2026-12-28", "2026/12/28 10:00", "2026.12.28,10:11:12", "2026-12-28; 1:2:3.4", "2026-12-28T10", "2026-12-28T", "2026-12-28T10:30", ;
         "2026-W53-1", "2026-362", "2026-366", "2024-366 1:00", "2026-000", "0000-00-00 10:00", "2026-13-01", "2026-12-28 10", "2026-12-28 10 pm", "10:00", "10", "10pm", "0:00 am", "12:00am", "12:00 pm", ;
         "10:00Z", "2026-12-28T10:00:00.123456789Z", "2026-12-28T10:00:00.1234567890Z", "2026-12-28T10:00+01:30", "2026-12-28T10:00-0130", "2026-12-28 10:00 UTC+2", "2026-12-28 0:30+01", "2026-12-28 10:00+13", "x", "", "  ", "2026-12-28x", "2026-1-1", "24:00", "10:60", "2026-12-281", "2026-12-28 10:00 x", "0:30+1" }
      x := NIL
      P( c )
      Show( { hb_StrToTS( c, @x ), x } )
   NEXT
   Show( { hb_Hour( t ), hb_Minute( t ), hb_Sec( t ), hb_TToN( t ), hb_TToMSec( t ), hb_TToSec( t ), hb_TToMin( t ), hb_TToHour( t ) } )
   Show( { hb_NToT( 2461403.5 ), hb_NToT( 0.25 ), hb_SecToT( 90000.5 ), hb_MSecToT( 1234567 ), hb_NToMSec( 1.5 ), hb_NToSec( 1.5 ), hb_NToMin( 0.1 ), hb_NToHour( 0.1 ) } )
   Show( hb_NToT( -1.25 ) )
   x := NIL
   Show( hb_UTCToTS( hb_TSToUTC( t ) ) == t )
   FOR EACH c IN { "00:15:00", "12:30", "13:00:01", "24:00", "9:05", "23:59:59", "", "1", "13", "25:00" }
      Show( { AmPm( c ), ElapTime( c, "12:00:00" ), ElapTime( "10:00:00", c ) } )
   NEXT
   Show( { Days( 100000 ), Days( "x" ), TString( 3661 ) } )
   Err( {|| hb_Week( 1 ) } )
   Err( {|| hb_TToS( "x" ) } )
   Err( {|| hb_CToT() } )
   Err( {|| hb_NToT( "1" ) } )
   Err( {|| hb_CDay() } )
   Err( {|| hb_DToC( 5 ) } )
   Err( {|| hb_CToD( 5 ) } )
   Err( {|| hb_StrToTS( 5 ) } )
   Err( {|| hb_DToT( "" ) } )
RETURN

#include "include/show.inc"

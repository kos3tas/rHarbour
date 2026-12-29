// rharbour-test: exit 1
// Type T (timestamp) according to xHarbour (hbdate.c hb_timeFormat, hb_datetimeEncode;
// hvm.c hb_vmSumDate, hb_vmMinus; dateshb.c DATETIME, TTOS, TTOC, HOUR, STOT).

PROCEDURE Main()
   LOCAL t := {^ 2026/12/15 13:45:30.25 }, t2 := {^ 2026/12/16 01:00 PM }, d := {^ 2026/12/15 }
   ? t, ValType( t ), t2
   ? TToS( t ), TToD( t ), TToC( t ), TToC( t, 2 ), Hour( t ), Minute( t ), Secs( t )
   ? t + 1, t - 1, t + 0.5, t - 0.25, 1 + t
   ? t2 - t, d - t, t - d, t - t
   ? t > d, t = d, t == d, t2 > t, t < t2, t = t
   ? Year( t ), Month( t ), Day( t ), DToS( t ), Empty( t ), Empty( SToT( "00000000" ) )
   ? SToT( "20261215235959.999" ), SToT( "20261215" ), DateTime( 2026, 1, 2, 3, 4, 5, 6 )
   SET TIME FORMAT TO "hh:mm pm"
   ? t, t2, {^ 00:30 AM }, Set( _SET_TIMEFORMAT )
   SET TIME FORMAT TO "h:m:s cccc"
   ? t
   SET TIME FORMAT TO "hh:mm:ss.ccc"
   ? Transform( t, "@D" ), Transform( t, "" ), Transform( t, "@E" )
   ? CToT( "12/15/26 13:45:30.25" ), CToT( "12/15/26" ), CToT( "13:45", 2 ), CToT( "bad" ), ValType( CToT( "" ) )
   SET DATE GERMAN
   SET TIME FORMAT TO "hh:mm:ss"
   ? CToT( "24.12.2026 18:00:01" )
   TRY
      t++
   CATCH
      ? "t++ error"
   END
   ? t + "x"
   RETURN

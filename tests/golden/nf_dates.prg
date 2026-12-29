// FT_* date and time functions of Nanforum; the same as in Harbour (hbnf).
#include "set.ch"
PROCEDURE P( ... )
   LOCAL x, c := ""
   FOR EACH x IN hb_AParams()
      c += V( x ) + " "
   NEXT
   OutStd( c + hb_eol() )
   RETURN
FUNCTION V( x )
   LOCAL y, c
   DO CASE
   CASE ValType( x ) == "A"
      c := "{"
      FOR EACH y IN x
         c += V( y ) + ","
      NEXT
      RETURN c + "}"
   CASE ValType( x ) == "C"
      RETURN "[" + x + "]"
   CASE ValType( x ) == "N"
      RETURN hb_ntos( Round( x, 6 ) )
   CASE ValType( x ) == "D"
      RETURN DToS( x )
   CASE ValType( x ) == "L"
      RETURN iif( x, "T", "F" )
   ENDCASE
   RETURN ValType( x )
PROCEDURE Main()
   LOCAL d, i, aD := { hb_SToD( "20240229" ), hb_SToD( "20231231" ), hb_SToD( "20250101" ), hb_SToD( "20260704" ), hb_SToD( "20200115" ) }
   Set( _SET_DATEFORMAT, "yyyy.mm.dd" )
   FOR EACH d IN aD
      P( "--", d )
      FOR i := -14 TO 14 STEP 7
         P( "madd", FT_MAdd( d, i ), FT_MAdd( d, i, .T. ) )
      NEXT
      P( "fday", FT_FDay( d ), FT_LDay( d ), FT_DayToBoW( d ), FT_DoY( d ), FT_WoY( d ), FT_Easter( d ) )
      FOR i := -1 TO 13
         P( "wk", i, FT_AddWkDy( d, Abs(i) ) )
      NEXT
      P( "wd", FT_Workdays( d, d + 20 ), FT_Workdays( d, d ), FT_WorkDays( d + 1, d + 2 ), FT_WorkDays( d, d - 5 ) )
      P( "year", FT_Year( d ), FT_Qtr( d ), FT_Month( d ), FT_Week( d ) )
      P( "acy", FT_AcctYear( d ), FT_AcctQtr( d ), FT_AcctMonth( d ), FT_AcctWeek( d ) )
      P( "adj", FT_AcctAdj( d ), FT_AcctAdj( d, .T. ), FT_AcctAdj( d + 1 ), FT_AcctAdj( d + 2 ), FT_AcctAdj( d + 3, .T. ), FT_AcctAdj( d + 5, .T. ) )
      FOR i := 1 TO 4
         P( "n", i, FT_Year( d ), FT_Qtr( d, i ), FT_Month( d, i ), FT_Week( d, i * 10 ), FT_AcctQtr( d, i ), FT_AcctMonth( d, i * 3 ), FT_AcctWeek( d, i * 13 ) )
      NEXT
      P( "doy", FT_DayOfYr( d ), FT_DayOfYr( d, 33 ), FT_DayOfYr( d, 33, .T. ) , FT_DayOfYr( d,, .T. ) )
   NEXT
   FT_DateCnfg( "1980.07.01", 2 )
   P( FT_DateCnfg() )
   FOR EACH d IN aD
      P( "year", FT_Year( d ), FT_Qtr( d ), FT_Month( d ), FT_Week( d ), FT_DayToBoW( d ) )
      P( "acy", FT_AcctYear( d ), FT_AcctQtr( d ), FT_AcctMonth( d ), FT_AcctWeek( d ), FT_DayOfYr( d ) )
      FOR i := 1 TO 4
         P( "n", i, FT_Qtr( d, i ), FT_Month( d, i ), FT_Week( d, i * 10 ), FT_AcctQtr( d, i ), FT_AcctMonth( d, i * 3 ), FT_AcctWeek( d, i * 13 ) )
      NEXT
   NEXT
   P( FT_Elapsed( hb_SToD( "20240101" ), hb_SToD( "20240105" ), "10:20:30", "12:22:33" ) )
   P( FT_ElTime( "10:20:30", "12:22:33" ), FT_ElTime( "12:22:33", "10:20:30" ), FT_ElapMin( "1020", "1233" ), FT_ElapMin( "2020", "1233" ) )
   P( FT_Mil2Min( "1729" ), FT_Min2Mil( 279 ), FT_Min2Mil( 1500 ), FT_Mil2Civ( "1640" ), FT_Mil2Civ( "0005" ), FT_Mil2Civ( "2400" ), FT_Mil2Civ( "1200" ) )
   P( FT_Civ2Mil( " 5:40 pm" ), FT_Civ2Mil( "12:05 am" ), FT_Civ2Mil( "12:05 pm" ), FT_Min2Dhm( 16789 ) )
   P( Len( FT_Sys2Mil() ), FT_SetCentury( .T. ), FT_SetCentury( .F. ), FT_SetCentury() )
   P( FT_Easter( 1999 ), FT_Easter( 2024 ), FT_Easter( 2000 ), FT_Easter( 1582 ), FT_Easter( 1583 ), FT_Easter( 1981 ), FT_Easter( 1954 ), FT_Easter(2049) )

/*
 * nfdate.prg – date and time functions of the Nanforum library (FT_*).
 *
 * After the documentation of Nanforum and the behaviour of Harbour
 * (`contrib/hbnf`) and xHarbour (`contrib/libnf`); the code is rHarbour's
 * own. The functions of periods (year, quarter, month, week) return
 * { cPeriod, dStart, dEnd }; the accounting ones move both ends to whole
 * weeks.
 */

/* The start of the year (its month and day count) and the first day of
   the week, set by FT_DateCnfg(). */
STATIC s_dYearStart, s_nWeekStart := 1

/* ----- settings ------------------------------------------------------ */

/* FT_DateCnfg( [cYearStart], [nFirstDay] ) -> { cYearStart, nFirstDay } */
FUNCTION FT_DateCnfg( cFYStart, nDow )

   LOCAL dStart

   IF s_dYearStart == NIL
      s_dYearStart := hb_SToD( "19800101" )
   ENDIF
   IF HB_ISSTRING( cFYStart ) .AND. ! Empty( dStart := CToD( cFYStart ) )
      /* no year starts on 29 February */
      IF Month( dStart ) == 2 .AND. Day( dStart ) == 29
         dStart--
      ENDIF
      s_dYearStart := dStart
   ENDIF
   IF HB_ISNUMERIC( nDow ) .AND. nDow > 0 .AND. nDow < 8
      s_nWeekStart := nDow
   ENDIF

   RETURN { hb_DToC( s_dYearStart, "yyyy.mm.dd" ), s_nWeekStart }

/* FT_SetCentury( [lOn] ) -> lOld */
FUNCTION FT_SetCentury( lNew )

   LOCAL lOld := __SetCentury()

   IF HB_ISLOGICAL( lNew )
      __SetCentury( lNew )
   ENDIF

   RETURN lOld

/* ----- helpers ------------------------------------------------------- */

/* The date and the number of a period: a number may come first. */
STATIC PROCEDURE PeriodArgs( dDate, nPeriod )

   IF HB_ISNUMERIC( dDate )
      nPeriod := dDate
      dDate := Date()
   ELSEIF ! HB_ISDATE( dDate )
      dDate := Date()
   ENDIF

   RETURN

/* The first day of a month; months out of 1 to 12 move the year. */
STATIC FUNCTION MonthStart( nYear, nMonth )

   LOCAL nMonths := nYear * 12 + nMonth - 1

   RETURN hb_SToD( StrZero( Int( nMonths / 12 ), 4 ) + ;
                   StrZero( nMonths % 12 + 1, 2 ) + "01" )

/* A period number out of its range is the last one. */
STATIC FUNCTION PeriodNumber( nPeriod, nLast )
   RETURN iif( nPeriod < 1 .OR. nPeriod > nLast, nLast, nPeriod )

/* ----- calendar ------------------------------------------------------ */

/* FT_MAdd( [dDate], [nMonths], [lEndOfMonth] ): moves a date by months.
   With lEndOfMonth the last day of a month stays the last day. */
FUNCTION FT_MAdd( dDate, nMonths, lMakeEOM )

   LOCAL dFirst, nLastDay, nDay

   IF ! HB_ISDATE( dDate )
      dDate := Date()
   ENDIF
   IF ! HB_ISNUMERIC( nMonths )
      nMonths := 0
   ENDIF
   nDay := Day( dDate )
   IF HB_ISLOGICAL( lMakeEOM ) .AND. lMakeEOM .AND. Day( dDate + 1 ) == 1
      nDay := 31
   ENDIF
   dFirst := MonthStart( Year( dDate ), Month( dDate ) + Int( nMonths ) )
   nLastDay := Day( FT_LDay( dFirst ) )

   RETURN dFirst + Min( nDay, nLastDay ) - 1

FUNCTION FT_FDay( dDate )

   IF ! HB_ISDATE( dDate )
      dDate := Date()
   ENDIF

   RETURN dDate - Day( dDate ) + 1

FUNCTION FT_LDay( dDate )

   IF ! HB_ISDATE( dDate )
      dDate := Date()
   ENDIF
   dDate += 45 - Day( dDate )

   RETURN dDate - Day( dDate )

/* FT_DayToBoW( [dDate] ): days from the beginning of the week. */
FUNCTION FT_DayToBoW( dDate )

   IF ! HB_ISDATE( dDate )
      dDate := Date()
   ENDIF

   RETURN ( DoW( dDate ) - s_nWeekStart + 7 ) % 7

FUNCTION FT_DoY( dDate )

   IF ! HB_ISDATE( dDate )
      RETURN NIL
   ENDIF

   RETURN dDate - MonthStart( Year( dDate ), 1 ) + 1

/* FT_WoY( dDate ): the week of the year; weeks start on Sunday. */
FUNCTION FT_WoY( dDate )

   IF ! HB_ISDATE( dDate )
      RETURN NIL
   ENDIF

   RETURN Int( ( FT_DoY( dDate ) + DoW( MonthStart( Year( dDate ), 1 ) ) - 2 ) / 7 ) + 1

/* FT_Easter( nYear | cYear | dDate ): Easter Sunday of the Gregorian
   calendar; an empty date up to 1582. */
FUNCTION FT_Easter( xYear )

   LOCAL nYear, nGold, nCent, nEpact, nMoon

   DO CASE
   CASE HB_ISSTRING( xYear )
      nYear := Val( xYear )
   CASE HB_ISDATE( xYear )
      nYear := Year( xYear )
   CASE HB_ISNUMERIC( xYear )
      nYear := Int( xYear )
   OTHERWISE
      nYear := 0
   ENDCASE
   IF nYear <= 1582
      RETURN hb_SToD( "" )
   ENDIF

   nGold := nYear % 19
   nCent := Int( nYear / 100 )
   nEpact := ( nCent - Int( nCent / 4 ) - Int( ( 8 * nCent + 13 ) / 25 ) + 19 * nGold + 15 ) % 30
   nEpact -= Int( nEpact / 28 ) * ( 1 - Int( 29 / ( nEpact + 1 ) ) * Int( ( 21 - nGold ) / 11 ) )
   nMoon := ( nYear + Int( nYear / 4 ) + nEpact + 2 - nCent + Int( nCent / 4 ) ) % 7

   /* days from 28 March */
   RETURN hb_SToD( StrZero( nYear, 4 ) + "0328" ) + nEpact - nMoon

/* FT_AddWkDy( dStart, nDays ): the number of calendar days to add to get
   nDays working days further. */
FUNCTION FT_AddWkDy( dStart, nDays )

   LOCAL nDow := DoW( dStart )
   LOCAL nFrom := iif( nDow == 7, nDays - 1, nDays + nDow - 2 )

   RETURN nFrom % 5 + 7 * Int( nFrom / 5 ) + 2 - iif( nDow == 7, 0, nDow )

/* FT_Workdays( dStart, dStop ): Mondays to Fridays between two dates,
   both included. */
FUNCTION FT_Workdays( dStart, dStop )

   LOCAL dFrom, dTo, nDays, nRest

   IF dStart == NIL .OR. dStop == NIL
      RETURN 0
   ENDIF
   dFrom := Min( dStart, dStop )
   dTo := Max( dStart, dStop )
   dFrom += { 1, 0, 0, 0, 0, 0, 2 }[ DoW( dFrom ) ]
   dTo -= { 2, 0, 0, 0, 0, 0, 1 }[ DoW( dTo ) ]
   IF dTo < dFrom
      RETURN 0
   ENDIF
   nDays := dTo - dFrom + 1
   nRest := nDays % 7
   IF nRest > 0 .AND. DoW( dTo ) < DoW( dFrom )
      nRest -= 2
   ENDIF

   RETURN Int( nDays / 7 ) * 5 + nRest

/* ----- periods ------------------------------------------------------- */

FUNCTION FT_Year( dDate )

   LOCAL dStart, dEnd

   IF ! HB_ISDATE( dDate )
      dDate := Date()
   ENDIF
   FT_DateCnfg()
   dStart := MonthStart( Year( dDate ) - iif( Month( dDate ) < Month( s_dYearStart ), 1, 0 ), ;
                         Month( s_dYearStart ) ) + Day( s_dYearStart ) - 1
   dEnd := FT_MAdd( dStart, 12 ) - 1

   RETURN { Str( Year( dEnd ), 4 ), dStart, dEnd }

/* Quarters and months: parts of nMonths months of the year. */
STATIC FUNCTION PartOfYear( dDate, nPart, nMonths )

   LOCAL aRet, nAt

   PeriodArgs( @dDate, @nPart )
   aRet := FT_Year( dDate )
   IF HB_ISNUMERIC( nPart )
      nAt := ( PeriodNumber( nPart, 12 / nMonths ) - 1 )
   ELSE
      nAt := Int( ( ( Month( dDate ) - Month( aRet[ 2 ] ) + 12 ) % 12 ) / nMonths )
   ENDIF
   aRet[ 1 ] += StrZero( nAt + 1, 2 )
   aRet[ 2 ] := FT_MAdd( aRet[ 2 ], nAt * nMonths )
   aRet[ 3 ] := FT_MAdd( aRet[ 2 ], nMonths ) - 1

   RETURN aRet

FUNCTION FT_Qtr( dDate, nQtr )
   RETURN PartOfYear( dDate, nQtr, 3 )

FUNCTION FT_Month( dDate, nMonth )
   RETURN PartOfYear( dDate, nMonth, 1 )

/* FT_Week( [dDate], [nWeek] ): the first and the last week of the year
   may be shorter. */
FUNCTION FT_Week( dDate, nWeek )

   LOCAL aRet, dFirst, dMonday

   PeriodArgs( @dDate, @nWeek )
   aRet := FT_Year( dDate )
   dFirst := aRet[ 2 ] - FT_DayToBoW( aRet[ 2 ] )
   IF HB_ISNUMERIC( nWeek )
      dDate := dFirst + 7 * ( PeriodNumber( nWeek, Int( ( aRet[ 3 ] - dFirst ) / 7 ) + 1 ) - 1 )
   ENDIF
   dMonday := dDate - FT_DayToBoW( dDate )
   aRet[ 1 ] += StrZero( Int( ( dMonday - dFirst ) / 7 ) + 1, 2 )
   aRet[ 2 ] := Max( dMonday, aRet[ 2 ] )
   aRet[ 3 ] := Min( dMonday + 6, aRet[ 3 ] )

   RETURN aRet

/* FT_DayOfYr( [dDate], [nDay], [lAccounting] ): the number of the day in
   the year, or with nDay its date as the first element. */
FUNCTION FT_DayOfYr( dDate, nDay, lIsAcct )

   LOCAL aRet

   IF HB_ISLOGICAL( dDate )
      lIsAcct := dDate
      dDate := Date()
   ENDIF
   PeriodArgs( @dDate, @nDay )
   aRet := iif( HB_ISLOGICAL( lIsAcct ), FT_AcctYear( dDate ), FT_Year( dDate ) )
   IF HB_ISNUMERIC( nDay )
      aRet[ 1 ] := aRet[ 2 ] + PeriodNumber( nDay, aRet[ 3 ] - aRet[ 2 ] + 1 ) - 1
   ELSE
      aRet[ 1 ] += StrZero( dDate - aRet[ 2 ] + 1, 3 )
   ENDIF

   RETURN aRet

/* ----- accounting periods -------------------------------------------- */

/* FT_AcctAdj( [dDate], [lIsEnd] ): the nearest start (end) of a week. */
FUNCTION FT_AcctAdj( dDate, lIsEnd )

   LOCAL nDays, nLimit := 3

   IF ! HB_ISDATE( dDate )
      dDate := Date()
   ENDIF
   IF HB_ISLOGICAL( lIsEnd ) .AND. lIsEnd
      nLimit := 2
   ENDIF
   nDays := FT_DayToBoW( dDate )

   RETURN dDate - nDays + iif( nDays > nLimit, 7, 0 ) - iif( nLimit == 2, 1, 0 )

STATIC FUNCTION AcctEnds( aPeriod )

   aPeriod[ 2 ] := FT_AcctAdj( aPeriod[ 2 ] )
   aPeriod[ 3 ] := FT_AcctAdj( aPeriod[ 3 ], .T. )

   RETURN aPeriod

/* The accounting period of a date; near its ends the date may belong to
   the neighbour. */
STATIC FUNCTION AcctPeriod( bPeriod, dDate, nPart )

   LOCAL aRet, cName, nYear, nAt

   PeriodArgs( @dDate, @nPart )
   aRet := AcctEnds( Eval( bPeriod, dDate ) )
   IF dDate < aRet[ 2 ]
      dDate := FT_MAdd( dDate, -1 )
      aRet := AcctEnds( Eval( bPeriod, dDate ) )
   ELSEIF dDate > aRet[ 3 ]
      dDate := FT_MAdd( dDate, 1 )
      aRet := AcctEnds( Eval( bPeriod, dDate ) )
   ENDIF
   IF HB_ISNUMERIC( nPart )
      aRet := AcctEnds( Eval( bPeriod, dDate, nPart ) )
   ENDIF
   cName := aRet[ 1 ]
   nYear := Val( Left( cName, 4 ) )
   nAt := Val( SubStr( cName, 5, 2 ) )
   aRet[ 1 ] := Str( nYear, 4 ) + StrZero( nAt, 2 )

   RETURN aRet

FUNCTION FT_AcctMonth( dDate, nMonth )
   RETURN AcctPeriod( {| d, n | FT_Month( d, n ) }, dDate, nMonth )

FUNCTION FT_AcctQtr( dDate, nQtr )
   RETURN AcctPeriod( {| d, n | FT_Qtr( d, n ) }, dDate, nQtr )

FUNCTION FT_AcctYear( dDate )

   LOCAL aRet

   IF ! HB_ISDATE( dDate )
      dDate := Date()
   ENDIF
   aRet := AcctEnds( FT_Year( dDate ) )
   IF dDate < aRet[ 2 ]
      aRet := AcctEnds( FT_Year( FT_MAdd( dDate, -1 ) ) )
   ELSEIF dDate > aRet[ 3 ]
      aRet := AcctEnds( FT_Year( FT_MAdd( dDate, 1 ) ) )
   ENDIF

   RETURN aRet

FUNCTION FT_AcctWeek( dDate, nWeek )

   LOCAL aRet, dFirst

   PeriodArgs( @dDate, @nWeek )
   aRet := FT_AcctYear( dDate )
   dFirst := aRet[ 2 ]
   IF HB_ISNUMERIC( nWeek )
      dDate := dFirst + 7 * ( PeriodNumber( nWeek, Int( ( aRet[ 3 ] - dFirst ) / 7 ) + 1 ) - 1 )
   ENDIF
   aRet[ 1 ] += StrZero( Int( ( dDate - dFirst ) / 7 ) + 1, 2 )
   aRet[ 2 ] := dDate - FT_DayToBoW( dDate )
   aRet[ 3 ] := aRet[ 2 ] + 6

   RETURN aRet

/* ----- time ---------------------------------------------------------- */

/* "hh:mm:ss" as seconds; the parts may have one digit. */
STATIC FUNCTION TimeSeconds( cTime )

   LOCAL aPart := hb_ATokens( cTime, ":" )

   RETURN Val( aPart[ 1 ] ) * 3600 + ;
      iif( Len( aPart ) > 1, Val( aPart[ 2 ] ) * 60, 0 ) + ;
      iif( Len( aPart ) > 2, Val( aPart[ 3 ] ), 0 )

/* FT_Elapsed( [dStart], [dEnd], [cTimeStart], [cTimeEnd] )
   -> { { nDays, nTotalDays }, { hours }, { minutes }, { seconds } } */
FUNCTION FT_Elapsed( dStart, dEnd, cTimeStart, cTimeEnd )

   LOCAL nTotal, nRest, nUnit, aRet := {}

   IF HB_ISSTRING( dStart )
      cTimeStart := dStart
   ENDIF
   IF HB_ISSTRING( dEnd )
      cTimeEnd := dEnd
   ENDIF
   IF ! HB_ISDATE( dStart )
      dStart := Date()
   ENDIF
   IF ! HB_ISDATE( dEnd )
      dEnd := Date()
   ENDIF
   nTotal := ( dEnd - dStart ) * 86400 + ;
      iif( HB_ISSTRING( cTimeEnd ), TimeSeconds( cTimeEnd ), 0 ) - ;
      iif( HB_ISSTRING( cTimeStart ), TimeSeconds( cTimeStart ), 0 )
   nRest := nTotal
   FOR EACH nUnit IN { 86400, 3600, 60, 1 }
      AAdd( aRet, { Int( nRest / nUnit ), nTotal / nUnit } )
      nRest -= ATail( aRet )[ 1 ] * nUnit
   NEXT

   RETURN aRet

/* FT_ElTime( cTime1, cTime2 ): the difference as "hh:mm:ss". */
FUNCTION FT_ElTime( cTime1, cTime2 )

   LOCAL nDiff := Int( Abs( TimeSeconds( cTime2 ) - TimeSeconds( cTime1 ) ) )

   RETURN Right( StrZero( Int( nDiff / 3600 ), 10 ), 2 ) + ":" + ;
      StrZero( Int( nDiff / 60 ) % 60, 2 ) + ":" + StrZero( nDiff % 60, 2 )

/* FT_ElapMin( cTime1, cTime2 ): minutes between two times "hhmm". */
FUNCTION FT_ElapMin( cTime1, cTime2 )
   RETURN FT_Mil2Min( cTime2 ) - FT_Mil2Min( cTime1 )

FUNCTION FT_Mil2Min( cTime )
   RETURN Int( Val( Left( cTime, 2 ) ) * 60 + Val( Right( cTime, 2 ) ) )

FUNCTION FT_Min2Mil( nMin )

   nMin := nMin % 1440

   RETURN StrZero( Int( nMin / 60 ), 2 ) + StrZero( Int( nMin % 60 ), 2 )

/* FT_Mil2Civ( "1405" ) -> " 2:05 pm"; midnight is "m", noon "n". */
FUNCTION FT_Mil2Civ( cTime )

   LOCAL nHour := Val( Left( cTime, 2 ) ), cMin := Right( cTime, 2 )
   LOCAL cHalf := iif( nHour < 12, " am", " pm" )

   IF cMin == "00"
      IF nHour == 0 .OR. nHour == 24
         RETURN "12:00 m"
      ELSEIF nHour == 12
         RETURN "12:00 n"
      ENDIF
   ENDIF
   IF nHour == 0
      nHour := 12
   ELSEIF nHour > 12
      nHour -= 12
   ENDIF

   RETURN Str( nHour, 2 ) + ":" + cMin + cHalf

/* FT_Civ2Mil( " 2:05 pm" ) -> "1405"; four spaces for a bad time. */
FUNCTION FT_Civ2Mil( cTime )

   LOCAL nHour, cMin, cHalf

   cTime := LTrim( cTime )
   cTime := Replicate( "0", 3 - At( ":", cTime ) ) + cTime
   nHour := Val( Left( cTime, 2 ) )
   cMin := SubStr( cTime, 4, 2 )
   cHalf := Upper( SubStr( cTime, 7, 1 ) )
   IF nHour == 12
      nHour := 0
   ENDIF

   DO CASE
   CASE cHalf == "A"
   CASE cHalf == "P"
      nHour += 12
   CASE cHalf $ "MN" .AND. ! Empty( cHalf ) .AND. nHour == 0 .AND. cMin == "00"
      nHour := iif( cHalf == "N", 12, 0 )
   OTHERWISE
      RETURN Space( 4 )
   ENDCASE

   RETURN StrZero( nHour, 2 ) + cMin

FUNCTION FT_Sys2Mil()
   RETURN Left( StrTran( Time(), ":" ), 4 )

/* FT_Min2Dhm( nMinutes ) -> { cDays, cHours, cMinutes } */
FUNCTION FT_Min2Dhm( nMin )
   RETURN { hb_ntos( Int( nMin / 1440 ) ), ;
            hb_ntos( Int( ( nMin % 1440 ) / 60 ) ), ;
            hb_ntos( Int( ( nMin % 1440 ) % 60 ) ) }

FUNCTION FT_SToD( cDate )
   RETURN hb_SToD( iif( HB_ISSTRING( cDate ) .AND. Len( cDate ) >= 8, Left( cDate, 8 ), "" ) )

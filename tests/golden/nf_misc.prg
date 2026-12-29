// FT_* functions of Nanforum for arrays, strings, numbers, bits, printer
// codes and settings; compared with Harbour (hbnf), except for
// FT_NToW() (single spaces) and FT_SaveArr() (dates as yyyymmdd).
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
   LOCAL a := { 5, 3, 9, 1, 7, 20 }, b := { "aa", "BBB", "c", 12, .T. }, c, n, h, i
   LOCAL d := { { 1, "abc" }, { 100, "abcdef" } }
   P( "asum", FT_ASum( a ), FT_ASum( a, 2, 4 ), FT_ASum( b ), FT_ASum( a, 0, 99 ), FT_ASum( a, 5, 2 ) )
   P( "avg", FT_AAvg( a ), FT_AAvg( a, 2, 4 ), FT_AAvg( {} ), FT_AMedian( a ), FT_AMedian( a, 1, 5 ) )
   P( "nom", FT_ANoMatches( a, {| x | x > 4 } ), FT_ANoMatches( a, {| x | x > 4 }, 3 ), FT_ANoMatches( a, {| x | x > 4 }, 3, 4 ) )
   P( "des", FT_ADesSort( { 5, 3, 9, 1, 7, 20 } ), FT_ADesSort( { 5, 3, 9, 1, 7, 20 }, 2, 4 ) )
   P( "add", FT_AAddition( { "a", "B" }, { "b", "a ", "C" } ), FT_AAddition( { "a", "B" }, { "b", "a ", "C" }, .F. ), FT_AAddition( { "a", "B" }, { "b", "a ", "C" }, .T., .F. ) )
   P( "len", FT_AEMaxLen( b ), FT_AEMinLen( b ), FT_AEMaxLen( d, 2 ), FT_AEMinLen( d, 1 ), FT_AEMaxLen( d ), FT_AEMaxLen( b, 1, 3 ), FT_AEMaxLen( b, 1, 3, 1 ) )
   P( "at2", FT_At2( "ab", "xxabyyABzzab" ), FT_At2( "ab", "xxabyyABzzab", 2 ), FT_At2( "ab", "xxabyyABzzab", 2, .F. ), FT_At2( "ab", "xxabyyABzzab", 5 ), FT_At2( "aa", "aaaa", 2 ), FT_At2( "aa", "aaaa", 3 ) )
   P( "rat2", FT_RAt2( "ab", "xxabyyABzzab" ), FT_RAt2( "ab", "xxabyyABzzab", 2 ), FT_RAt2( "ab", "xxabyyABzzab", 2, .F. ), FT_RAt2( "aa", "aaaaa", 2 ) )
   P( "ith", FT_FindITh( "ab", "xxabyyABzzab", 2 ), FT_FindITh( "ab", "xxabyyABzzab", 2, .F. ), FT_FindITh( "aa", "aaaa", 2 ), FT_FindITh( "aa", "aaaa", 3 ) , FT_FindITh( "aa", "xaaxaaaa", 3 ) )
   P( "occ", FT_NoOccur( "ab", "xxabyyABzzab" ), FT_NoOccur( "ab", "xxabyyABzzab", .F. ), FT_NoOccur( "ab", "xxabyyABzzab", .T. ), FT_NoOccur( "", "abc" ) )
   P( "prop", FT_Proper( "john o'neil-SMITH mcDonald MCGUIRE Mcduck 1st" ), FT_Proper( "joe McCloud" ) )
   FOR EACH c IN { "Smith", "Schmidt", "MacDonald", "McDonald", "Knight", "Wright", "Physics", "Xavier", "Thompson", ;
         "Aeon", "Gnome", "Which", "Whole", "Judge", "Edgy", "Social", "Asia", "Asian Cia", "Session", "Patch", "Scythe", ;
         "Yellow", "Boyer", "Night", "Bough", "Sign", "Hannah", "Oh Hey", "Climb", "Singing", "Zigzag", "Quick", "Voice", "Buzz Lightyear", "of the world", "", "a", "Fisch", "Church", "Accident", "O'Brien 42", "Nation", "ylwy ayi" }
      P( "met", c, FT_Metaph( c ), FT_Metaph( c, 9 ) )
   NEXT
   P( "gcd", FT_GCD( 10, 15 ), FT_GCD( -108, 54 ), FT_GCD( 102, 54 ), FT_GCD( 0, 5 ), FT_GCD( 7, 13 ) )
   P( "npv", FT_NetPV( 10000, 10, { 10000, 15000, 16000, 17000 } ), FT_NetPV( 10000, 10, { 10000, 15000, 16000, 17000 }, 2 ) )
   FOR EACH n IN { 1234.5678, -7.125, 0, 0.1, 99.995, 13 }
      FOR EACH h IN { "D", "F", "W" }
         FOR EACH c IN { "N", "U", "D" }
            P( "rnd", n, h, c, FT_Round( n,, h, c ), FT_Round( n, 1, h, c ), FT_Round( n, 8, h, c ), FT_Round( n, 0, h, c ), FT_Round( n, 5, h, c, 0.01 ) )
         NEXT
      NEXT
   NEXT
   FOR EACH n IN { 1, 7, 10, 11, 20, 21, 99, 100, 101, 110, 999, 1000, 1001, 1100, 0, 999999 }
      P( "ntow", n, FT_NToW( n ) )
   NEXT
   P( "d2e", FT_D2E( 1234.56 ), FT_D2E( 0.00012, 3 ), FT_D2E( 5 ), FT_D2E( 999999999, 2 ), FT_D2E( 0 ), FT_D2E( 100 ), FT_D2E(1000,2) )
   P( "e2d", FT_E2D( "1.2345E3" ), FT_E2D( "5E-3" ), FT_E2D( "-1.5E2" ) )
   P( "hex", FT_Hex2Dec( "FF" ), FT_Hex2Dec( "10a" ), FT_Dec2Bin( 5 ), FT_Dec2Bin( 255 ), FT_Byt2Bit( "A" ), FT_Byt2Hex( "z" ) )
   FOR EACH n IN { 0, 1, -1, 12345, -98765.43, 1234567890 }
      c := FT_Sqzn( n, 10, 2 )
      P( "sqz", n, hb_StrToHex( c ), FT_Unsqzn( c, 10, 2 ), hb_StrToHex( FT_Sqzn( n ) ), FT_Unsqzn( FT_Sqzn( n ) ), hb_StrToHex( FT_Sqzn( n, 13 ) ) )
   NEXT
   P( "desc", hb_StrToHex( FT_Descend( "abc" + Chr( 0 ) ) ), FT_Descend( 5 ), FT_Descend( .T. ), FT_Descend( hb_SToD( "20240101" ) ) )
   P( "bits", FT_IsBit( "A", 0 ), FT_IsBit( "A", 1 ), FT_IsBitOn( 5, 2 ), FT_BitSet( "A", 1 ), FT_BitClr( "A", 0 ), FT_ByteAnd( "A", "B" ), FT_ByteOr( "A", "B" ), hb_StrToHex( FT_ByteXor( "A", "B" ) ), hb_StrToHex( FT_ByteNot( "A" ) ), hb_StrToHex( FT_ByteNeg( "A" ) ) )
   P( "xtoy", FT_XToY( 12, "C" ), FT_XToY( "12", "N" ), FT_XToY( .T., "N" ), FT_XToY( "Y", "L", .T. ), FT_XToY( ".T.", "L" ), FT_XToY( 0, "L" ), FT_XToY( 10, "D" ), FT_XToY( hb_SToD( "20240101" ), "C" ), FT_XToY( 5, "A" ), Eval( FT_XToY( 5, "B" ) ), FT_XToY( .F., "C" ), FT_XToY( "x", "C" ) )
   P( "esc", FT_EscCode( "\027E\\a\12b\999" ), FT_EscCode( "abc\" ) )
   FOR EACH c IN { '27,116,1', '27,"x",0', '27,"Abc",0,' + Chr( 38 ) + '1B', '/GRAPHIC', '/italic', '/PICTURE', '/COND', '/ROMAN,/SANS', '/NLQ,/DRAFT', '/ELITE,/PICA', '/EMPHOFF', '/EMPH', '/SPANISH,/USA', '/SKIPOFF', '/SKIP', '/FF', '/INIT', '/ONE,/TWO', '/FAST,/SLOW', '/ON,/OFF', '/BELL', '/CAN', '/1/6', '/1/8', '/SI', '/RESET', '/EJECT', Chr( 38 ) + 'a,' + Chr( 38 ) + '0A,' + Chr( 38 ) + 'ff', '256,0,65' }
      P( "pchr", c, hb_StrToHex( FT_PChr( c ) ) )
   NEXT
   P( "save", FT_SaveArr( { "abc", 12.5, .T., hb_SToD( "20240102" ), { 1, { "x" } }, {} }, "x_.arr", @n ), n )
   P( hb_MemoRead( "x_.arr" ) )
   P( FT_RestArr( "x_.arr", @n ), n )
   FErase( "x_.arr" )
   P( "dir", FT_MkDir( "x_d" ), FT_ChDir( "x_d" ), FT_ChDir( ".." ), FT_RmDir( "x_d" ), FT_RmDir( "x_d" ), FT_MkDir( 5 ) )
   P( "linked", FT_Linked( "Main(),V()" ), FT_Linked( "Main() None()" ) )
   P( Len( FT_SaveSets() ) > 40, FT_RestSets( FT_SaveSets() ) )
   P( "sleep", FT_Sleep( 0.01 ) )

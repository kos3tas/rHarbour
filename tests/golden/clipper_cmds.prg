// Clipper commands: SET DEFAULT/PATH (tables, indexes and File() found
#include "set.ch"
// there), COPY FILE, RENAME, ERASE, DELETE FILE, TYPE, LIST, DISPLAY,
// DO … WITH, ADir(), SoundEx(), Word(), FKLabel(), IsAffirm(), NationMsg(),
// hb_FNameSplit/Merge(), CLOSE FORMAT. Output of xHarbour.
MEMVAR m

PROCEDURE Main()
   LOCAL x := 1, c := "Sub", aName[ 3 ], aSize[ 3 ], cPath, cName, cExt
   PRIVATE m := 10
   SET DATE ANSI
   SET CENTURY ON
   ? Set( _SET_DEFAULT ), Set( _SET_PATH )
   DirMake( "data" )
   DirMake( "lib" )
   SET DEFAULT TO data
   SET PATH TO lib
   ? Set( _SET_DEFAULT ), Set( _SET_PATH )
   dbCreate( "t1", { { "NAME", "C", 6, 0 }, { "N", "N", 5, 1 } } )
   ? File( "data/t1.dbf" ), File( "t1.dbf" )
   USE t1
   APPEND BLANK
   REPLACE NAME WITH "Ann", N WITH 1.5
   APPEND BLANK
   REPLACE NAME WITH "Bob", N WITH 22
   DELETE
   INDEX ON NAME TO t1i
   ? File( "data/t1i.ntx" )
   CLOSE
   USE t1 INDEX t1i
   ? Used(), Upper( ordBagName( 1 ) )
   GO TOP
   LIST
   LIST NAME, N * 2 OFF FOR N > 2
   GO TOP
   DISPLAY NAME, Deleted()
   DISPLAY ALL NAME
   CLOSE
   FRename( "data/t1.dbf", "lib/t2.dbf" )
   USE t2
   ? Used(), RecCount()
   CLOSE
   SET DEFAULT TO
   SET PATH TO
   ? Set( _SET_DEFAULT ), Set( _SET_PATH ), File( "t2.dbf" )

   MemoWrit( "one.txt", "line1" + Chr( 13 ) + Chr( 10 ) + "line2", .F. )
   COPY FILE one.txt TO two.txt
   ? File( "two.txt" ), MemoRead( "two.txt" ) == MemoRead( "one.txt" )
   RENAME two.txt TO three.txt
   ? File( "two.txt" ), File( "three.txt" )
   ? ADir( "*.txt" ), ADir( "*.txt", aName, aSize ), aSize[ AScan( aName, "one.txt" ) ]
   ERASE three.txt
   ? File( "three.txt" )
   TYPE one.txt
   DELETE FILE one.txt
   ? File( "one.txt" )

   DO Sub WITH x, m, x + 1
   ? x, m
   DO &c WITH x, m, 3
   ? x
   DO NoArgs

   ? SoundEx( "Robert" ), SoundEx( "Rupert" ), SoundEx( "Tymczak" ), SoundEx( "" ), SoundEx( "Lloyd" )
   ? Word( 3.7 ), FKLabel( 3 ), FKLabel( 41 ), FKMax(), IsAffirm( "y" ), IsAffirm( "n" ), IsNegative( "N" )
   ? NationMsg( 1 ), NationMsg( 12 ), "[" + NationMsg( 14 ) + "]"
   hb_FNameSplit( "dir/name.ext", @cPath, @cName, @cExt )
   ? cPath, cName, cExt, StrTran( hb_FNameMerge( "a", "b", "c" ), "\", "/" ), hb_FNameMerge( "a/", "b", ".x" )
   CLOSE FORMAT
   ? "end"
RETURN

PROCEDURE Sub( p1, p2, p3 )
   ? "sub", p1, p2, p3
   p1 := p1 + 100
   p2 := -1
RETURN

PROCEDURE NoArgs()
   ? "noargs", PCount()
RETURN

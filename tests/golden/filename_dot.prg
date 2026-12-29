// A lone dot is a token of its own: commands join it with its neighbours into
// a file name (USE data.dbf, SET ALTERNATE TO out.txt). The output is that of
// real xHarbour (GTCGI).
PROCEDURE Main()
   SET ALTERNATE TO fdot.txt
   SET ALTERNATE ON
   ?? "written"
   SET ALTERNATE OFF
   SET ALTERNATE TO
   ? File( "fdot.txt" ), MemoRead( "fdot.txt" )
   FErase( "fdot.txt" )
   dbCreate( "fdot", { { "A", "C", 3, 0 } } )
   USE fdot.dbf NEW
   ? Alias(), FCount()
   CLOSE fdot
   USE fdot.dbf ALIAS second NEW
   ? Alias()
   CLOSE second
   FErase( "fdot.dbf" )
   ? File( "fdot.dbf" )
   RETURN

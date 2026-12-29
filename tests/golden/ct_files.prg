PROCEDURE Main()
   LOCAL h, n, cName, aNames
   FErase( "ctf_a.txt" ) ; FErase( "ctf_b.txt" ) ; FErase( "ctf_c.txt" ) ; FErase( "ctf_d.txt" )
   DirRemove( "ctf_dir" )
   h := FCreate( "ctf_a.txt" )
   FWrite( h, Replicate( "abcdefghij", 123 ) )
   FClose( h )
   ? "DirMake", DirMake( "ctf_dir" ), DirMake( "ctf_dir" ) < 0
   ? "DirName", Left( DirName(), 1 ) $ "/\\"
   ? "FileSize", FileSize( "ctf_a.txt" ), FileSize( "ctf_none.txt" )
   ? "FileDate", FileDate( "ctf_a.txt" ) == Date(), Empty( FileDate( "ctf_none.txt" ) )
   ? "FileTime", Len( FileTime( "ctf_a.txt" ) ), SubStr( FileTime( "ctf_a.txt" ), 3, 1 ), "[" + FileTime( "ctf_none.txt" ) + "]"
   ? "SetFDaTi", SetFDaTi( "ctf_a.txt", SToD( "20240229" ), "13:45:07" )
   ? "  ->", DToS( FileDate( "ctf_a.txt" ) ), FileTime( "ctf_a.txt" )
   ? "SetFDaTi", SetFDaTi( "ctf_a.txt", "08:09:10", SToD( "20231231" ) )
   ? "  ->", DToS( FileDate( "ctf_a.txt" ) ), FileTime( "ctf_a.txt" )
   ? "SetFDaTi none", SetFDaTi( "ctf_none.txt", SToD( "20240101" ), "10:00:00" )
   ? "FileCDati", FileCDati()
   ? "FileCopy", FileCopy( "ctf_a.txt", "ctf_b.txt" ), FileCOpen()
   ? "  ->", FileSize( "ctf_b.txt" ), DToS( FileDate( "ctf_b.txt" ) ), FileTime( "ctf_b.txt" )
   ? "FileCopy none", FileCopy( "ctf_none.txt", "ctf_c.txt" ), File( "ctf_c.txt" )
   ? "FileCDati", FileCDati( .F. ), FileCDati()
   ? "FileCopy", FileCopy( "ctf_a.txt", "ctf_c.txt" ), FileDate( "ctf_c.txt" ) == Date()
   FileCDati( .T. )
   ? "FileAppend", FileAppend( "ctf_a.txt", "ctf_b.txt" ), FileSize( "ctf_b.txt" )
   ? "FileAppend new", FileAppend( "ctf_a.txt", "ctf_d.txt" ), FileSize( "ctf_d.txt" )
   ? "FileAppend none", FileAppend( "ctf_none.txt", "ctf_d.txt" ), FileSize( "ctf_d.txt" )
   ? "RenameFile", RenameFile( "ctf_d.txt", "ctf_dir/ctf_d.txt" ), File( "ctf_dir/ctf_d.txt" )
   ? "RenameFile none", RenameFile( "ctf_none.txt", "ctf_x.txt" )
   ? "FileMove", FileMove( "ctf_dir/ctf_d.txt", "ctf_d.txt" ), File( "ctf_d.txt" )
   ? "DeleteFile", DeleteFile( "ctf_d.txt" ), DeleteFile( "ctf_d.txt" ), File( "ctf_d.txt" )
   ? "DirRemove", DirRemove( "ctf_dir" )
   ? "FileDelete", FileDelete( "ctf_?.txt" ), File( "ctf_a.txt" ), File( "ctf_b.txt" )
   ? "FileDelete none", FileDelete( "ctf_?.txt" )
   // FileSeek() as xHarbour has it on Windows (on Unix it finds nothing)
   MemoWrit( "ctf_s1.txt", "12345", .F. )
   MemoWrit( "ctf_s2.txt", "1234567", .F. )
   aNames := {}
   cName := FileSeek( "ctf_s?.txt" )
   DO WHILE ! Empty( cName )
      AAdd( aNames, cName + Str( FileSize() ) + Str( Len( FileTime() ) ) + " " + ;
         iif( FileDate() == Date(), "today", DToS( FileDate() ) ) + Str( FileAttr() ) )
      cName := FileSeek()
   ENDDO
   ASort( aNames )
   AEval( aNames, {| c | QOut( "FileSeek", c ) } )
   ? "FileSeek end", "[" + FileSeek() + "]", "[" + FileSeek( "ctf_none*" ) + "]"
   ? "FileAttr", FileAttr( "ctf_none.txt" )
   ? "FileDelete", FileDelete( "ctf_s*.txt" ), File( "ctf_s1.txt" )
   ? "DriveType", ValType( DriveType( "C" ) )
   ? "NumDiskL", ValType( NumDiskL() )
   ? "DiskName", ValType( DiskName() )
   ? "Os", ValType( Os() ), Len( Os() ) > 0
RETURN

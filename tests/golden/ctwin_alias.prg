// rharbour-test: args --gt dump
// WAlias() gives the current window a new handle. xHarbour leaves its current
// window on the old handle and then fails; rHarbour moves the current window
// along, so this output is not from xHarbour.
PROCEDURE Main()
   LOCAL c
   WOpen( 1, 1, 5, 20 )
   WOpen( 3, 3, 8, 30 )
   OutStd( WAlias( 300 ), WAlias( 1 ), WAlias( 2 ), WSelect(), Chr( 10 ) )
   OutStd( WAlias( 7 ), WSelect(), WNum(), Chr( 10 ) )
   c := WList()
   OutStd( Len( c ), Asc( c ), Asc( SubStr( c, 2 ) ), Asc( SubStr( c, 3 ) ), Chr( 10 ) )
   ? "seven"
   WSelect( 1 )
   OutStd( WSelect(), WNum(), Chr( 10 ) )
   WSelect( 0 )
   c := WList()
   OutStd( Len( c ), Asc( c ), Asc( SubStr( c, 2 ) ), Asc( SubStr( c, 3 ) ), Chr( 10 ) )
   WAClose()
   OutStd( WNum(), Asc( WList() ), Len( WList() ), Chr( 10 ) )
   RETURN

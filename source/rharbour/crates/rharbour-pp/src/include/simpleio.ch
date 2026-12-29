// Plain input and output without the screen.

#ifndef _SIMPLEIO_CH
#define _SIMPLEIO_CH

#command ?  [<x,...>] => ( OutStd( hb_eol() ) [, OutStd( <x> )] )
#command ?? [<x,...>] => OutStd( <x> )

#command ACCEPT TO <v> => <v> := StrTran( StrTran( FReadStr( 0, 256 ), Chr( 13 ) ), Chr( 10 ) )
#command ACCEPT <prompt> TO <v> => ? <prompt> ; ACCEPT TO <v>

#endif

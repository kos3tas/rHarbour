/*
 * hbeol.ch – line ends for hb_FReadLine().
 * Part of rHarbour.
 */

#ifndef RH_HBEOL_CH
#define RH_HBEOL_CH

#define EOL_DOS         ( Chr( 13 ) + Chr( 10 ) )
#define EOL_WINDOWS     ( Chr( 13 ) + Chr( 10 ) )
#define EOL_UNIX        Chr( 10 )
#define EOL_LINUX       Chr( 10 )
#define EOL_DOS_LINUX   { Chr( 13 ) + Chr( 10 ), Chr( 10 ) }
#define EOL_MAC         ( Chr( 10 ) + Chr( 13 ) )

#endif

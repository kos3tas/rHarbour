/*
 * common.ch – logical constants, type tests and the DEFAULT and UPDATE
 * commands, as in xHarbour (part of rHarbour).
 */

#ifndef HB_COMMON_CH_
#define HB_COMMON_CH_

#define TRUE    .T.
#define FALSE   .F.
#define YES     .T.
#define NO      .F.

/* Type tests */
#xtranslate ISNIL( <x> )       => HB_ISNIL( <x> )
#xtranslate ISARRAY( <x> )     => HB_ISARRAY( <x> )
#xtranslate ISBLOCK( <x> )     => HB_ISBLOCK( <x> )
#xtranslate ISCHARACTER( <x> ) => HB_ISSTRING( <x> )
#xtranslate ISDATE( <x> )      => HB_ISDATE( <x> )
#xtranslate ISLOGICAL( <x> )   => HB_ISLOGICAL( <x> )
#xtranslate ISMEMO( <x> )      => HB_ISMEMO( <x> )
#xtranslate ISNUMBER( <x> )    => HB_ISNUMERIC( <x> )
#xtranslate ISOBJECT( <x> )    => HB_ISOBJECT( <x> )
#xtranslate ISPOINTER( <x> )   => HB_ISPOINTER( <x> )

/* DEFAULT <var> TO <value> [, ...] assigns only a NIL variable */
#xcommand DEFAULT <v1> TO <x1> [, <vn> TO <xn> ] => ;
          IF <v1> == NIL ; <v1> := <x1> ; END ;
          [; IF <vn> == NIL ; <vn> := <xn> ; END ]

#command UPDATE <v1> IF <exp> TO <v2> => IF <exp> ; <v1> := <v2> ; END

#ifndef HB_SYMBOL_UNUSED
   #define HB_SYMBOL_UNUSED( symbol )  ( symbol )
#endif

#endif

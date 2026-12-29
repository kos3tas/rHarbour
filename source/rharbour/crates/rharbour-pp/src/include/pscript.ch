/*
 * Constants and commands of the PageScript-compatible printing of
 * rHarbour (the PS* functions of lib/pscript.prg).
 *
 * Written for rHarbour: the names and values are those that programs
 * written for PageScript 32 (PScript.ch of Pagescript32.com) use.
 */

#ifndef _PSCRIPT_CH
#define _PSCRIPT_CH

/* Output devices (PSSetDevice()) */
#define DEV_PRINTER                       1
#define DEV_PREVIEW                       2
#define DEV_PDFFILE                       3
#define DEV_RESERVED                      4
#define DEV_EMFFILE                       5

/* Printer numbers of PageScript for Clipper */
#define PRN_DEFAULT                       0
#define PRN_PREVIEW                       -1
#define PRN_PDF                           -2

/* Error codes (PSInit(), PSBeginDoc()) */
#define PSE_NOERROR                       0
#define PSE_NOPRINTER                     1
#define PSE_DLLNOTLOADED                  2
#define PSE_NOTINITIALIZED                3
#define PSE_TIMEDOUT                      5

/* The current setting */
#define APS_DEFAULT                       -999

/* Font names */
#define APS_SYSTEM                        "Courier New"
#define APS_COURIER                       "Courier New"
#define APS_ARIAL                         "Arial"
#define APS_TIMES                         "Times New Roman"
#define APS_DINGBATS                      "WingDings"
#define APS_VERDANA                       "Verdana"

/* Font styles */
#define APS_PLAIN                         0
#define APS_BOLD                          1
#define APS_ITALIC                        2
#define APS_UNDERLINE                     4
#define APS_STRIKEOUT                     8
#define APS_BOLDITALIC                    APS_BOLD

/* Justification */
#define APS_LEFT                          0
#define APS_RIGHT                         1
#define APS_CENTER                        2
#define APS_DECIMAL                       3

/* Units */
#define APS_TEXT                          0
#define APS_MILL                          1
#define APS_CENT                          2
#define APS_INCH                          3
#define APS_PIXEL                         4
#define APS_PICA                          5
#define APS_POINT                         6
#define APS_TWIPS                         7
#define APS_CLIP                          8

/* Orientation */
#define APS_PORTRAIT                      1
#define APS_LANDSCAPE                     2

/* Barcodes */
#define APS_BC39                          1
#define APS_BC128                         2
#define APS_BCYAN                         -12

/* Colors: Clipper palette, APS_NONE = no color */
#define APS_BLACK                         -1
#define APS_BLUE                          -2
#define APS_GREEN                         -3
#define APS_CYAN                          -4
#define APS_RED                           -5
#define APS_MAGENTA                       -6
#define APS_BROWN                         -7
#define APS_PALEGRAY                      -8
#define APS_GRAY                          -9
#define APS_BBLUE                         -10
#define APS_BGREEN                        -11
#define APS_BRED                          -13
#define APS_BMAGENTA                      -14
#define APS_YELLOW                        -15
#define APS_WHITE                         -16
#define APS_NONE                          -255

/* Fill patterns */
#define APS_SOLID                         0
#define APS_CLEAR                         1
#define APS_BDIAGONAL                     2
#define APS_FDIAGONAL                     3
#define APS_CROSS                         4
#define APS_DIAGCROSS                     5
#define APS_HORIZONTAL                    6
#define APS_VERTICAL                      7

/* Watermark */
#define AWM_NONE                          0
#define AWM_FOREGROUND                    1
#define AWM_BACKGROUND                    2

/* Coordinate systems */
#define APS_LEFTTOP                       0
#define APS_TOPLEFT                       1

/* Printer capabilities (PSGetPrinterCapsEx()) */
#define APC_PAPERWIDTH                    1
#define APC_PAPERHEIGHT                   2
#define APC_AREAWIDTH                     3
#define APC_AREAHEIGHT                    4
#define APC_TOPMARGIN                     5
#define APC_LEFTMARGIN                    6
#define APC_HPIXELS                       7
#define APC_VPIXELS                       8
#define APC_BITSPIXEL                     9

/* States of the preview window */
#define PWS_MINIMIZED                     0
#define PWS_MAXIMIZED                     1
#define PWS_NORMAL                        2
#define PWS_NORMALCENTERED                3
#define PWS_AUTO                          4

/* Character sets */
#define ANSI_CHARSET                      0
#define ARABIC_CHARSET                    178
#define BALTIC_CHARSET                    186
#define EASTEUROPE_CHARSET                238
#define GREEK_CHARSET                     161
#define HEBREW_CHARSET                    177
#define RUSSIAN_CHARSET                   204
#define TURKISH_CHARSET                   162

/* Paper sizes */
#define DMPAPER_LETTER                    1
#define DMPAPER_FIRST                     DMPAPER_LETTER
#define DMPAPER_LETTERSMALL               2
#define DMPAPER_TABLOID                   3
#define DMPAPER_LEDGER                    4
#define DMPAPER_LEGAL                     5
#define DMPAPER_STATEMENT                 6
#define DMPAPER_EXECUTIVE                 7
#define DMPAPER_A3                        8
#define DMPAPER_A4                        9
#define DMPAPER_A4SMALL                   10
#define DMPAPER_A5                        11
#define DMPAPER_B4                        12
#define DMPAPER_B5                        13
#define DMPAPER_FOLIO                     14
#define DMPAPER_QUARTO                    15
#define DMPAPER_10X14                     16
#define DMPAPER_11X17                     17
#define DMPAPER_NOTE                      18
#define DMPAPER_ENV_9                     19
#define DMPAPER_ENV_10                    20
#define DMPAPER_ENV_11                    21
#define DMPAPER_ENV_12                    22
#define DMPAPER_ENV_14                    23
#define DMPAPER_CSHEET                    24
#define DMPAPER_DSHEET                    25
#define DMPAPER_ESHEET                    26
#define DMPAPER_ENV_DL                    27
#define DMPAPER_ENV_C5                    28
#define DMPAPER_ENV_C3                    29
#define DMPAPER_ENV_C4                    30
#define DMPAPER_ENV_C6                    31
#define DMPAPER_ENV_C65                   32
#define DMPAPER_ENV_B4                    33
#define DMPAPER_ENV_B5                    34
#define DMPAPER_ENV_B6                    35
#define DMPAPER_ENV_ITALY                 36
#define DMPAPER_ENV_MONARCH               37
#define DMPAPER_ENV_PERSONAL              38
#define DMPAPER_FANFOLD_US                39
#define DMPAPER_FANFOLD_STD_GERMAN        40
#define DMPAPER_FANFOLD_LGL_GERMAN        41
#define DMPAPER_ISO_B4                    42
#define DMPAPER_JAPANESE_POSTCARD         43
#define DMPAPER_9X11                      44
#define DMPAPER_10X11                     45
#define DMPAPER_15X11                     46
#define DMPAPER_ENV_INVITE                47
#define DMPAPER_RESERVED_48               48
#define DMPAPER_RESERVED_49               49
#define DMPAPER_LETTER_EXTRA              50
#define DMPAPER_LEGAL_EXTRA               51
#define DMPAPER_TABLOID_EXTRA             52
#define DMPAPER_A4_EXTRA                  53
#define DMPAPER_LETTER_TRANSVERSE         54
#define DMPAPER_A4_TRANSVERSE             55
#define DMPAPER_LETTER_EXTRA_TRANSVERSE   56
#define DMPAPER_A_PLUS                    57
#define DMPAPER_B_PLUS                    58
#define DMPAPER_LETTER_PLUS               59
#define DMPAPER_A4_PLUS                   60
#define DMPAPER_A5_TRANSVERSE             61
#define DMPAPER_B5_TRANSVERSE             62
#define DMPAPER_A3_EXTRA                  63
#define DMPAPER_A5_EXTRA                  64
#define DMPAPER_B5_EXTRA                  65
#define DMPAPER_A2                        66
#define DMPAPER_A3_TRANSVERSE             67
#define DMPAPER_A3_EXTRA_TRANSVERSE       68
#define DMPAPER_LAST                      DMPAPER_A3_EXTRA_TRANSVERSE
#define DMPAPER_USER                      256

/* Paper bins */
#define DMBIN_UPPER                       1
#define DMBIN_FIRST                       DMBIN_UPPER
#define DMBIN_ONLYONE                     1
#define DMBIN_LOWER                       2
#define DMBIN_MIDDLE                      3
#define DMBIN_MANUAL                      4
#define DMBIN_ENVELOPE                    5
#define DMBIN_ENVMANUAL                   6
#define DMBIN_AUTO                        7
#define DMBIN_TRACTOR                     8
#define DMBIN_SMALLFMT                    9
#define DMBIN_LARGEFMT                    10
#define DMBIN_LARGECAPACITY               11
#define DMBIN_CASSETTE                    14
#define DMBIN_FORMSOURCE                  15
#define DMBIN_LAST                        DMBIN_FORMSOURCE
#define DMBIN_USER                        256

/* Paper bins of Xerox 4525 */
#define XEROX_4525_1_W98                  1
#define XEROX_4525_2_W98                  2
#define XEROX_4525_3_W98                  258
#define XEROX_4525_4_W98                  259
#define XEROX_4525_5_W98                  260
#define XEROX_4525_1_W2K                  262
#define XEROX_4525_2_W2K                  261
#define XEROX_4525_3_W2K                  260
#define XEROX_4525_4_W2K                  259
#define XEROX_4525_5_W2K                  258

/* Duplex */
#define DMDUP_SIMPLEX                     1
#define DMDUP_VERTICAL                    2
#define DMDUP_HORIZONTAL                  3

/* Commands */

#translate RGB( <r>, <g>, <b> ) => ( <r> + ( <g> * 256 ) + ( <b> * 65536 ) )

#xcommand ABORT     => PSAbort()
#xcommand ENDDOC    => PSEndDoc()
#xcommand ENDRAWDOC => PSEndRawDoc()
#xcommand NEWPAGE   => PSNewPage()

#xcommand BEGINDOC [<w: WITH, USING> <prn>] [TITLE <title>] ;
            [ORIENTATION <orient>] [COPIES <copies>] ;
      => PSBeginDoc( <prn>, <title>, <orient>, <copies> )

#xcommand BEGINRAWDOC [<w: WITH, USING> <prn>] [TITLE <title>] ;
      => PSBeginRawDoc( <prn>, <title> )

#xcommand @ <t>, <l> [TO <b>, <r>] BITMAP <file> [COLOR <clr>] [<kr: KEEPRATIO>] ;
      => PSBitmap( <t>, <l>, <b>, <r>, <file>, <clr>, <.kr.> )

#xcommand @ <t>, <l> [, <b>, <r>] BITMAP <file> [COLOR <clr>] [<kr: KEEPRATIO>] ;
      => PSBitmap( <t>, <l>, <b>, <r>, <file>, <clr>, <.kr.> )

#xcommand @ <t>, <l> ELLIPSE [TO] <b>, <r> [THICKNESS <th>] ;
            [COLOR <border> [, <fill>]] [PATTERN <pat>] ;
      => PSEllipse( <t>, <l>, <b>, <r>, <th>, <border>, <fill>, <pat> )

#xcommand @ <t>, <l> FRAME [TO] <b>, <r> [THICKNESS <th>] ;
            [COLOR <border> [, <fill>]] [PATTERN <pat>] ;
      => PSFrame( <t>, <l>, <b>, <r>, <th>, <border>, <fill>, <pat> )

#xcommand @ <t>, <l> LINE [TO] <b>, <r> [THICKNESS <th>] [COLOR <clr>] ;
      => PSLine( <t>, <l>, <b>, <r>, <th>, <clr> )

#xcommand @ <t>, <l> TO <b>, <r> TEXTBOX <text> [JUSTIFY <j>] [FONT <f>] ;
            [<p: POINT, SIZE> <size>] [STYLE <st>] [COLOR <fg> [, <bg>]] ;
            [THICKNESS <th>] ;
      => PSTextBox( <t>, <l>, <b>, <r>, <text>, <j>, <f>, <size>, <st>, <fg>, <bg>, <th> )

#xcommand @ <t>, <l>, <b>, <r> TEXTBOX <text> [JUSTIFY <j>] [FONT <f>] ;
            [<p: POINT, SIZE> <size>] [STYLE <st>] [COLOR <fg> [, <bg>]] ;
            [THICKNESS <th>] ;
      => PSTextBox( <t>, <l>, <b>, <r>, <text>, <j>, <f>, <size>, <st>, <fg>, <bg>, <th> )

#xcommand @ <t>, <l> TEXTOUT <x> [PICTURE <pic>] [JUSTIFY <j>] [FONT <f>] ;
            [<p: POINT, SIZE> <size>] [STYLE <st>] [COLOR <fg> [, <bg>]] ;
            [<a: ANGLE, ROTATE> <angle>] ;
      => PSTextOut( <t>, <l>, <x>, <pic>, <j>, <f>, <size>, <st>, <fg>, <bg>, <angle> )

#endif

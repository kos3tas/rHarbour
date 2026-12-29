/*
 * dbu.ch - shared constants of the table managers DBU and rTab.
 */

#ifndef DBU_CH_
#define DBU_CH_

#define CRLF         ( Chr( 13 ) + Chr( 10 ) )
#define UTF8_MARK    ( Chr( 239 ) + Chr( 187 ) + Chr( 191 ) )

/* The code page of the program: its texts and the screen. */
#define DBU_PAGE     "CS852"

/* An index definition, see DbuIndexes(). */
#define IX_BAG       1
#define IX_TAG       2
#define IX_KEY       3
#define IX_FOR       4
#define IX_UNIQUE    5
#define IX_DESCEND   6
#define IX_CUSTOM    7

/* A check box: the check mark of the default style is another letter in
   CP852. */
#define CHECK_STYLE  "[X ]"

/* Colours. */
#define CLR_DESK     "W/B"
#define CLR_BAR      "N/W"
#define CLR_MENU     "N/W,W+/R,N+/W,W/R,R/W,W+/R"
#define CLR_BROWSE   "W+/B,N/BG,GR+/B,N/W,N+/B,W/R"
#define CLR_FORM     "W+/BG,W+/B,,,W+/B"
#define CLR_LIST     "N/W,W+/R,,,N/W"
#define CLR_ERROR    "W+/R"

/* Commands of the menu. */
#define CMD_OPEN      11
#define CMD_NEW       12
#define CMD_CSVTABLE  13
#define CMD_NEXT      14
#define CMD_CLOSE     15
#define CMD_QUIT      16
#define CMD_APPEND    21
#define CMD_DELETE    22
#define CMD_CARD      23
#define CMD_FIND      24
#define CMD_FINDNEXT  25
#define CMD_GOTO      26
#define CMD_FILTER    27
#define CMD_CELL      28
#define CMD_NOFILTER  29
#define CMD_HIDE      30
#define CMD_REPLACE   31
#define CMD_TOTALS    32
#define CMD_PACK      33
#define CMD_ZAP       34
#define CMD_STRUCT    41
#define CMD_SHOWPAGE  42
#define CMD_CONVERT   43
#define CMD_ORDER     51
#define CMD_NEWINDEX  52
#define CMD_DELINDEX  53
#define CMD_REINDEX   54
#define CMD_OPENINDEX 55
#define CMD_COPY      61
#define CMD_SORT      62
#define CMD_CSVOUT    63
#define CMD_APPENDDBF 64
#define CMD_CSVIN     65
#define CMD_TEXTIN    66
#define CMD_HELP      71
#define CMD_ABOUT     72
#define CMD_LOG       73
#define CMD_UNDO      35
#define CMD_REDO      36
#define CMD_HISTORY   37

#endif

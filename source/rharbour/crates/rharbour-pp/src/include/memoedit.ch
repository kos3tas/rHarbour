/*
 * memoedit.ch - MemoEdit() user function modes and return codes
 * (the values Clipper and xHarbour document).
 */

#ifndef _MEMOEDIT_CH
#define _MEMOEDIT_CH

/* modes passed to the user function */
#define ME_IDLE         0
#define ME_UNKEY        1
#define ME_UNKEYX       2
#define ME_INIT         3
#define ME_REQUEST      4

/* values the user function returns */
#define ME_DEFAULT      0
#define ME_IGNORE       32
#define ME_DATA         33
#define ME_TOGGLEWRAP   34
#define ME_TOGGLESCROLL 35
#define ME_WORDRIGHT    100
#define ME_BOTTOMRIGHT  101
#define ME_PASTE        110

#endif

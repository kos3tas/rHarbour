/*
 * achoice.ch – modes and answers of the AChoice() user function. Built
 * into rHarbour; the values are those of the Clipper and xHarbour
 * interface.
 */

#ifndef _ACHOICE_CH
#define _ACHOICE_CH

/* Modes passed to the user function */
#define AC_IDLE         0   /* Idle */
#define AC_HITTOP       1   /* Attempt to move above the first item */
#define AC_HITBOTTOM    2   /* Attempt to move below the last item */
#define AC_EXCEPT       3   /* Keystroke exception */
#define AC_NOITEM       4   /* No selectable item */

/* Answers of the user function */
#define AC_ABORT        0   /* Leave AChoice() and return 0 */
#define AC_SELECT       1   /* Choose the current item */
#define AC_CONT         2   /* Go on */
#define AC_GOTO         3   /* Go to the next item starting with the key */
#define AC_REDRAW       4   /* Draw the list again */

#endif /* _ACHOICE_CH */

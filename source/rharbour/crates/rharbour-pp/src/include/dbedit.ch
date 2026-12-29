/*
 * dbedit.ch – modes of the DbEdit() user function and the values it
 * returns, as in Clipper and xHarbour (part of rHarbour).
 */

#ifndef _DBEDIT_CH
#define _DBEDIT_CH

/* Modes passed to the user function */
#define DE_INIT        -1   /* before the first key (xHarbour)      */
#define DE_IDLE         0   /* no keys waiting                      */
#define DE_HITTOP       1   /* move past the top of the file        */
#define DE_HITBOTTOM    2   /* move past the bottom of the file     */
#define DE_EMPTY        3   /* no records in the work area          */
#define DE_EXCEPT       4   /* a key DbEdit() does not handle       */

/* Values returned by the user function */
#define DE_ABORT        0   /* leave DbEdit()                       */
#define DE_CONT         1   /* go on                                */
#define DE_REFRESH      2   /* read and display all rows again      */

#endif

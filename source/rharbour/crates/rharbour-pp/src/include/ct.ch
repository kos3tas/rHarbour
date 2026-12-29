/*
 * Constants of CT in rHarbour.
 *
 * Written for rHarbour: the names and values are those that programs
 * written for CA-Clipper Tools (ct.ch of xHarbour and Harbour) use.
 */

#ifndef _CT_CH
#define _CT_CH 1

#include "error.ch"

#define CT_SUBSYSTEM                 "CT"

/* CSetArgErr(): severity of argument errors */
#define CT_ARGERR_WHOCARES           ES_WHOCARES
#define CT_ARGERR_WARNING            ES_WARNING
#define CT_ARGERR_ERROR              ES_ERROR
#define CT_ARGERR_CATASTROPHIC       ES_CATASTROPHIC
#define CT_ARGERR_IGNORE             -1      /* not reported */

/* SetMathErr(): the state of the error handler and its modes */
#define CT_MATHERR_STATUS_NOTFOUND   -1
#define CT_MATHERR_STATUS_INACTIVE   0
#define CT_MATHERR_STATUS_ACTIVE     1
#define CT_MATHERR_MODE_NONE         0
#define CT_MATHERR_MODE_DEFAULT      1
#define CT_MATHERR_MODE_USER         2
#define CT_MATHERR_MODE_USERDEFAULT  3

/* SetAtLike() */
#define CT_SETATLIKE_EXACT           0
#define CT_SETATLIKE_WILDCARD        1

#endif

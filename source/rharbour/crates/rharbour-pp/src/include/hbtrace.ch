/*
 * hbtrace.ch – levels of HB_TRACE(). rHarbour has no trace log, the command does nothing.
 * Part of rHarbour.
 */

#ifndef RH_HBTRACE_CH
#define RH_HBTRACE_CH

#define HB_TR_ALWAYS                 0
#define HB_TR_FATAL                  1
#define HB_TR_ERROR                  2
#define HB_TR_WARNING                3
#define HB_TR_INFO                   4
#define HB_TR_DEBUG                  5
#define HB_TR_LAST                   6

#define HB_TR_DEFAULT                HB_TR_WARNING
#ifndef HB_TR_LEVEL
#define HB_TR_LEVEL                  HB_TR_DEFAULT
#endif

#xtranslate HB_TRACE_STEALTH( <l>, <x,...> ) => NIL
#xtranslate HB_TRACE( <l>, <x,...> )         => NIL

#endif

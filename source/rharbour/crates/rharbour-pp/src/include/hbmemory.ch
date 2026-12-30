/*
 * hbmemory.ch – numbers of Memory().
 * Part of rHarbour.
 */

#ifndef RH_HBMEMORY_CH
#define RH_HBMEMORY_CH

/* rHarbour takes memory as it needs it: the first three and HB_MEM_CONV
   give a large constant, the others 0. */
#define HB_MEM_CHAR          0     /* free for variables (KB) */
#define HB_MEM_BLOCK         1     /* longest string (KB) */
#define HB_MEM_RUN           2     /* for RUN (KB) */

#define HB_MEM_VM            3
#define HB_MEM_EMS           4
#define HB_MEM_FM            101
#define HB_MEM_FMSEGS        102
#define HB_MEM_SWAP          103
#define HB_MEM_CONV          104
#define HB_MEM_EMSUSED       105

#define HB_MEM_USED          1001
#define HB_MEM_USEDMAX       1002
#define HB_MEM_STACKITEMS    1003
#define HB_MEM_STACK         1004
#define HB_MEM_STACK_TOP     1005
#define HB_MEM_LIST_BLOCKS   1006
#define HB_MEM_BLOCKS        1007
#define HB_MEM_STATISTICS    1008
#define HB_MEM_CANLIMIT      1009

#endif

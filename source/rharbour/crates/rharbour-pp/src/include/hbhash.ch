/*
 * hbhash.ch – modes of hb_HAutoAdd() and hb_HMerge().
 * Part of rHarbour.
 */

#ifndef RH_HBHASH_CH
#define RH_HBHASH_CH

#define HB_HAUTOADD_NEVER              0x00
#define HB_HAUTOADD_ACCESS             0x01
#define HB_HAUTOADD_ASSIGN             0x02
#define HB_HAUTOADD_ALWAYS             0x03
#define HB_HAUTOADD_REFERENCE          HB_HAUTOADD_ALWAYS

#define HB_HMERGE_UNION                0
#define HB_HMERGE_INTERSECT            1
#define HB_HMERGE_DIFFERENCE           2
#define HB_HMERGE_REMOVE               3

#endif

// Defines the collector settings the `SCIVOLO_GC_*` options of the link give, which replace the
// runtime's defaults (native/scivolo/gc_config.c); their environment variables still override them.
#include <stddef.h>

#ifdef SCIVOLO_GC_INITIAL_HEAP_SIZE
size_t scivolo_gc_initial_heap_size(void) { return SCIVOLO_GC_INITIAL_HEAP_SIZE; }
#endif

#ifdef SCIVOLO_GC_MAX_HEAP_SIZE
size_t scivolo_gc_max_heap_size(void) { return SCIVOLO_GC_MAX_HEAP_SIZE; }
#endif

#ifdef SCIVOLO_GC_TIME_RATIO
double scivolo_gc_time_ratio(void) { return SCIVOLO_GC_TIME_RATIO; }
#endif

#ifdef SCIVOLO_GC_MAX_FREE_RATIO
double scivolo_gc_max_free_ratio(void) { return SCIVOLO_GC_MAX_FREE_RATIO; }
#endif

// The collector settings of gc_config.h as Scala Native builds them without a
// GarbageCollectorConfig; an executable's own definitions replace these weak ones.

#if defined(SCALANATIVE_GC_IMMIX)

#include <stddef.h>
#include "immix_commix/Constants.h"

// The defaults of `timeRatio` and `maxFreeRatio` in Scala Native's GarbageCollectorConfig.
#define DEFAULT_TIME_RATIO 0.05
#define DEFAULT_MAX_FREE_RATIO 0.8

size_t Heap_getMemoryLimit(void);

__attribute__((weak)) size_t scivolo_gc_initial_heap_size(void) { return DEFAULT_MIN_HEAP_SIZE; }

__attribute__((weak)) size_t scivolo_gc_max_heap_size(void) { return Heap_getMemoryLimit(); }

__attribute__((weak)) double scivolo_gc_time_ratio(void) { return DEFAULT_TIME_RATIO; }

__attribute__((weak)) double scivolo_gc_max_free_ratio(void) { return DEFAULT_MAX_FREE_RATIO; }

#endif

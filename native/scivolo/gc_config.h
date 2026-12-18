// Takes the collector settings of Scala Native's gc/shared/GCConfig.h that an executable may set
// (crates/aot/c/gc_config.c) from functions; included in every source of the runtime.

#ifndef SCIVOLO_GC_CONFIG_H
#define SCIVOLO_GC_CONFIG_H
#ifndef __ASSEMBLER__

__SIZE_TYPE__ scivolo_gc_initial_heap_size(void);
__SIZE_TYPE__ scivolo_gc_max_heap_size(void);
double scivolo_gc_time_ratio(void);
double scivolo_gc_max_free_ratio(void);

#define SCALANATIVE_GC_CONFIG_INITIAL_HEAP_SIZE scivolo_gc_initial_heap_size()
#define SCALANATIVE_GC_CONFIG_MAX_HEAP_SIZE scivolo_gc_max_heap_size()
#define SCALANATIVE_GC_CONFIG_TIME_RATIO scivolo_gc_time_ratio()
#define SCALANATIVE_GC_CONFIG_MAX_FREE_RATIO scivolo_gc_max_free_ratio()

#endif
#endif

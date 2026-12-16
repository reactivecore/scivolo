// Collector start-up, allocation, the thread's state, and lookups the generated code calls:
// itable and proxy search and trait tests.
#define _GNU_SOURCE
#include "state.h"
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#ifdef __linux__
#include <sys/prctl.h>
#endif

// Stops the program with SIGABRT and without a core dump.
static _Noreturn void stop(void) {
#ifdef __linux__
    prctl(PR_SET_DUMPABLE, 0);
#endif
    abort();
}

extern void *scivolo_aot_modules[];
extern const int64_t scivolo_aot_modules_count;
extern const struct {
    void *start;
    int64_t size;
} scivolo_aot_globals[];
extern const int64_t scivolo_aot_globals_count;

void scivolo_GC_init(void *low, void *high);
void scalanative_GC_add_roots(void *low, void *high);
void *scalanative_GC_alloc(void *info, uint64_t size);
void *scalanative_GC_alloc_array(void *info, uint64_t length, uint64_t stride);

THREAD_LOCAL scivolo_aot_state_t scivolo_aot_state;

void scivolo_aot_thread_enter(void);
void scivolo_aot_stack_sync(void);

// The calling thread's state, which compiled code entered from C or back from a continuation's
// switch of stacks puts into the pinned register; set up at the thread's first entry, with the
// bounds of the stack that runs.
scivolo_aot_state_t *scivolo_aot_current_state(void) {
#ifdef SCALANATIVE_MULTITHREADING_ENABLED
    if (scivolo_aot_state.stack_high == 0)
        scivolo_aot_thread_enter();
    else
        scivolo_aot_stack_sync();
#endif
    return &scivolo_aot_state;
}

// Throws `exc` from C: the calling Scala code finds it after the call returns.
void scalanative_throw(void *exc) { scivolo_aot_state.exception = exc; }

void scivolo_aot_fault_init(void);
void scivolo_aot_threads_init(void);
void scivolo_aot_thread_stack(char **low, char **high);
void scivolo_aot_stack_init(char *low, char *high);

// Starts the collector on the calling thread's whole stack, with the module slots and the
// thread's state as roots, and sets the stack limit.
void scivolo_aot_start_gc(void) {
#ifdef SCALANATIVE_MULTITHREADING_ENABLED
    scivolo_aot_threads_init();
#endif
    char *low, *high;
    scivolo_aot_thread_stack(&low, &high);
    scivolo_GC_init(low, high);
    scalanative_GC_add_roots(scivolo_aot_modules, scivolo_aot_modules + scivolo_aot_modules_count);
    scalanative_GC_add_roots(&scivolo_aot_state, &scivolo_aot_state + 1);
    for (int64_t i = 0; i < scivolo_aot_globals_count; i++) {
        char *start = scivolo_aot_globals[i].start;
        scalanative_GC_add_roots(start, start + scivolo_aot_globals[i].size);
    }
    scivolo_aot_fault_init();
    scivolo_aot_state.main_thread = 1;
    scivolo_aot_stack_init(low, high);
}

// An array keeps its length, its stride and its elements at ARRAY_LENGTH, ARRAY_STRIDE and
// ARRAY_HEADER, which the command line defines (ObjectHeader::c_options in classes/header.rs).

// The alignment of stackalloc memory, that of the collector's objects.
#define STACKALLOC_ALIGN 16
// The bytes between an array's header and its 16-byte aligned stackalloc memory.
#define STACKALLOC_PAD ((STACKALLOC_ALIGN - ARRAY_HEADER % STACKALLOC_ALIGN) % STACKALLOC_ALIGN)

// Zeroed memory for a stackalloc of `count` values of `size` bytes, aligned to STACKALLOC_ALIGN, in
// a new conservatively scanned array of class `blob` (BlobArray) whose address goes to `*slot`. The
// array starts STACKALLOC_PAD bytes before the memory and is one byte longer, so that a pointer to
// the end of the memory is one into the array. Stops the program when an array cannot be that long.
void *scivolo_aot_stackalloc(void **slot, void *blob, uint64_t count, uint64_t size) {
    uint64_t bytes;
    if (__builtin_mul_overflow(count, size, &bytes) || bytes >= INT32_MAX - STACKALLOC_PAD) {
        fprintf(stderr, "scivolo-aot: a stackalloc of %llu values of %llu bytes is too large\n",
                (unsigned long long)count, (unsigned long long)size);
        stop();
    }
    int32_t length = (int32_t)bytes + 1 + STACKALLOC_PAD;
    char *array = scalanative_GC_alloc_array(blob, length, 1);
    *(int32_t *)(array + ARRAY_STRIDE) = -length;
    *slot = array;
    return array + ARRAY_HEADER + STACKALLOC_PAD;
}

// A zeroed object of `size` bytes with metadata `info`.
void *scivolo_aot_alloc(void *info, int64_t size) { return scalanative_GC_alloc(info, size); }

// A zeroed array of `length` elements of `stride` bytes with metadata `info`.
void *scivolo_aot_alloc_array(void *info, int64_t length, int64_t stride) {
    return scalanative_GC_alloc_array(info, length, stride);
}

typedef struct {
    uint64_t key;
    void *method;
} ItableEntry;

// The method with `key` in an itable sorted by key, or NULL; for a structural call, the
// reflective proxy.
void *scivolo_aot_dynmethod(const ItableEntry *table, int64_t len, uint64_t key) {
    int64_t lo = 0, hi = len;
    while (lo < hi) {
        int64_t mid = lo + (hi - lo) / 2;
        if (table[mid].key < key)
            lo = mid + 1;
        else
            hi = mid;
    }
    return lo < len && table[lo].key == key ? table[lo].method : NULL;
}

// The method with `key` in an itable sorted by key.
// Temporary until #115 (AbstractMethodError): a missing method stops the program.
void *scivolo_aot_itable(const ItableEntry *table, int64_t len, uint64_t key) {
    void *method = scivolo_aot_dynmethod(table, len, key);
    if (method)
        return method;
    fprintf(stderr, "scivolo-aot: no method for interface call %llx\n", (unsigned long long)key);
    stop();
}

// Reports code that names a class the classpath lacks, reached at run time, and stops.
void scivolo_aot_missing(const char *what) {
    fprintf(stderr, "scivolo-aot: reached code that needs %s\n", what);
    stop();
}

// `Array[Class]` of every class of the program.
extern char scivolo_aot_classes[];

// The bounds of the pointers to every class's metadata, which `Class.forName` searches.
void *scalanative_static_classlist_section(void) {
    static void *bounds[2];
    int32_t count = *(const int32_t *)(scivolo_aot_classes + ARRAY_LENGTH);
    bounds[0] = scivolo_aot_classes + ARRAY_HEADER;
    bounds[1] = (char *)bounds[0] + sizeof(void *) * (int64_t)count;
    return bounds;
}

// Whether `trait` is among the `count` traits at `interfaces`.
int8_t scivolo_aot_has_trait(void *const *interfaces, int32_t count, const void *trait) {
    for (int32_t i = 0; i < count; i++)
        if (interfaces[i] == trait)
            return 1;
    return 0;
}

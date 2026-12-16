// What Scala Native's linker and runtime provide for Immix, provided by scivolo at run time instead.

#include <stddef.h>
#include <stdint.h>
#include <stdlib.h>
#include "nativeThreadTLS.h"
#include "immix/MutatorThread.h"
#include "immix/State.h"
#include "shared/GCHooks.h"

void scalanative_GC_init(void);
void scalanative_GC_collect(void);
void Heap_exitWithOutOfMemory(const char *details);

SN_ThreadLocal ThreadInfo currentThreadInfo;

// Weak: the VM answers this call itself.
__attribute__((weak)) ThreadInfo *scalanative_currentThreadInfo(void) { return &currentThreadInfo; }

// Roots of each green thread: `frames` points to its frame stack's [low end, top]; [low, high)
// is its native stack while suspended, empty while running.
typedef struct {
    uintptr_t *frames;
    uintptr_t low, high;
} ScivoloThreadRoots;

ScivoloThreadRoots *scivolo_threads = NULL;
int scivolo_threads_count = 0;

void scivolo_GC_set_threads(ScivoloThreadRoots *threads, int count) {
    scivolo_threads = threads;
    scivolo_threads_count = count;
}

// Words of dead native stack one step of scivolo_clear_dead_stack zeroes, under a page.
#define SCIVOLO_CLEAR_WORDS 256
// Steps in a row that found only zeros after which the clearing stops.
#define SCIVOLO_CLEAR_CLEAN_STEPS 4
// Native stack above the thread's lowest address the clearing leaves alone.
#define SCIVOLO_CLEAR_FLOOR (64 * 1024)

// Zeroes the dead native stack below the caller, one frame of SCIVOLO_CLEAR_WORDS at a time,
// until SCIVOLO_CLEAR_CLEAN_STEPS steps in a row were zero already or `floor` is near.
static __attribute__((noinline)) int scivolo_clear_dead_stack(char *floor, int clean) {
    // Left uninitialized: holds the words the dead stack had there, which the loop reads.
    volatile uintptr_t dead[SCIVOLO_CLEAR_WORDS];
    int dirty = 0;
    for (int i = 0; i < SCIVOLO_CLEAR_WORDS; i++) {
        if (dead[i] != 0) {
            dead[i] = 0;
            dirty = 1;
        }
    }
    clean = dirty ? 0 : clean + 1;
    if (clean < SCIVOLO_CLEAR_CLEAN_STEPS && (char *)dead > floor + 2 * sizeof(dead)) {
        clean = scivolo_clear_dead_stack(floor, clean);
    }
    return clean + (int)dead[0];
}

// Zeroes the dead native stack below the collector, then scans each green thread's frame stack
// and, while it is suspended, its native stack.
static void scivolo_scan_threads(void *data, GC_ScanRangeFn *scan, void *ctx) {
    char *low = (char *)currentThreadInfo.stackTop;
    char *high = (char *)currentThreadInfo.stackBottom;
    char *here = (char *)&low;
    if (low != NULL && here > low + SCIVOLO_CLEAR_FLOOR && here < high) {
        scivolo_clear_dead_stack(low + SCIVOLO_CLEAR_FLOOR, 0);
    }
    for (int i = 0; i < scivolo_threads_count; i++) {
        ScivoloThreadRoots *t = &scivolo_threads[i];
        if (t->frames != NULL) {
            scan(ctx, (void *)t->frames[0], (void *)t->frames[1]);
        }
        if (t->high > t->low) {
            scan(ctx, (void *)t->low, (void *)t->high);
        }
    }
}

// Makes the thread's stack [low, high).
static void scivolo_set_stack(void *low, void *high) {
    currentThreadInfo.stackTop = low;
    currentThreadInfo.stackBottom = high;
    currentThreadInfo.stackSize = (char *)high - (char *)low;
    currentThreadInfo.maxStackSize = currentThreadInfo.stackSize;
}

// Makes the collector scan the calling code's native stack up to `high`, within [low, high).
void scivolo_GC_switch_stack(void *low, void *high) {
    scivolo_set_stack(low, high);
    currentMutatorThread->stackBottom = (word_t **)high;
}

// Writes the bounds of the stack the calling thread runs on, as the collector knows them, to
// `low` and `high`, NULL before they are set, its guard page to `guard`, and the lowest address
// inaccessible with that page to `guard_low`, NULL but on a continuation's stack.
void scivolo_GC_running_stack(void **low, void **high, void **guard, void **guard_low) {
    ThreadInfo *info = scalanative_currentThreadInfo();
    *low = info->stackTop;
    *high = info->stackBottom;
    *guard = info->stackGuardPage;
    *guard_low = info->stackGuardLow;
}

// An object's address and size in bytes.
typedef struct {
    uintptr_t addr, size;
} ScivoloLiveObject;

// Writes the first `count` allocated objects to `out`, if not NULL, and returns how many there
// are; right after a collection, which sweeps every block, these are the live ones.
static size_t scivolo_allocated_objects(ScivoloLiveObject *out, size_t count) {
    size_t found = 0;
    for (word_t *at = heap.heapStart; at < heap.heapEnd; at += ALLOCATION_ALIGNMENT_WORDS) {
        if (!ObjectMeta_IsAllocated(Bytemap_Get(heap.bytemap, at))) {
            continue;
        }
        if (out != NULL && found < count) {
            out[found] = (ScivoloLiveObject){(uintptr_t)at, Object_Size((Object *)at)};
        }
        found++;
    }
    return found;
}

// Collects without scanning the calling thread's native stack and registers, on which no VM code
// may be running, and returns how many objects stay.
size_t scivolo_GC_collect(void) {
    atomic_store(&currentMutatorThread->inHost, true);
    scalanative_GC_collect();
    atomic_store(&currentMutatorThread->inHost, false);
    return scivolo_allocated_objects(NULL, 0);
}

// Writes the first `count` objects to `out`, called right after `scivolo_GC_collect`.
void scivolo_GC_live_objects(ScivoloLiveObject *out, size_t count) {
    scivolo_allocated_objects(out, count);
}

// Whether `address` lies in the collector's heap.
bool scivolo_GC_in_heap(void *address) { return Heap_IsWordInHeap(&heap, (word_t *)address); }

// Starts the collector on the calling thread, whose stack spans [low, high), marked
// initialized for the collector to report cleared weak references.
void scivolo_GC_init(void *low, void *high) {
    scivolo_set_stack(low, high);
    currentThreadInfo.isMainThread = true;
    currentThreadInfo.isInitialized = true;
    scalanative_GC_init();
    if (!scalanative_GC_add_root_provider(scivolo_scan_threads, NULL)) {
        abort();
    }
}

void StackTrace_PrintStackTrace(void) {}

// The VM installs no stack overflow guards, so a thread ending has none to remove. Weak, as
// the definitions below: a native executable links its own.
__attribute__((weak)) void scalanative_StackOverflowGuards_close(void) {}

// The VM cannot throw from inside an allocation: an exhausted heap ends the program.
__attribute__((weak)) void *scalanative_createOutOfMemoryError(void) { return NULL; }

__attribute__((weak)) void scalanative_throw(void *obj) { Heap_exitWithOutOfMemory("allocation"); }

__attribute__((weak)) void scalanative_throwOutOfMemoryErrorFallback(void) {
    Heap_exitWithOutOfMemory("allocation");
}

void scalanative_GC_set_weak_references_collected_callback(void (*callback)(void));

// Set when a collection cleared weak references; the VM runs the program's handler later.
volatile int scivolo_weak_refs_collected = 0;

static void scivolo_note_weak_refs(void) { scivolo_weak_refs_collected = 1; }

void scivolo_GC_watch_weak_refs(void) {
    scalanative_GC_set_weak_references_collected_callback(scivolo_note_weak_refs);
}

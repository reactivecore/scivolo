// What Scala Native's linker and runtime provide for Immix, provided by scivolo at run time instead.

#include <stddef.h>
#include <stdint.h>
#include <stdlib.h>
#include "nativeThreadTLS.h"
#include "immix/MutatorThread.h"
#include "immix/State.h"
#include "shared/GCHooks.h"

void scalanative_GC_init(void);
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

// Scans each green thread's frame stack and, while it is suspended, its native stack.
static void scivolo_scan_threads(void *data, GC_ScanRangeFn *scan, void *ctx) {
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

// The wait for a module another thread constructs, which module_load.c calls, in executables
// with multithreading: a virtual thread spins with back-off, a platform thread waits in Scala
// Native's `waitForModuleInitialization`.
#include "state.h"
#include <errno.h>
#include <sched.h>
#include <stdatomic.h>
#include <stdbool.h>
#include <stdint.h>
#include <time.h>

typedef _Atomic(void **) *ModuleSlot;

// `scalanative_awaitForInitialization` of Scala Native (codegen/modules.rs).
void **scivolo_aot_await_module(ModuleSlot slot, void *class_info);
void scalanative_GC_set_mutator_thread_state(int state);

// The metadata of `java.lang.VirtualThread`, or 0 in a program without virtual threads
// (codegen/modules.rs).
extern void *scivolo_aot_virtual_thread_class;

// `GC_MutatorThreadState_Managed` and `_Unmanaged` of ScalaNativeGC.h.
#define MANAGED 0
#define UNMANAGED 1
// The bit module_load.c sets in a slot while a thread constructs its module.
#define CONSTRUCTING ((uintptr_t)1)
// The yields of a waiting virtual thread before it sleeps.
#define YIELDS 100
// The first and the longest sleep of a waiting virtual thread, in nanoseconds.
#define FIRST_SLEEP_NS 1000
#define LONGEST_SLEEP_NS 1000000

// Whether the calling thread runs a virtual thread.
static bool in_virtual_thread(void) {
    void **thread = scivolo_aot_state.thread[0];
    return thread != 0 && scivolo_aot_virtual_thread_class != 0 &&
           *thread == scivolo_aot_virtual_thread_class;
}

// Waits until `slot` holds no construction, without taking part in collections: yields YIELDS
// times, then sleeps for doubling times up to LONGEST_SLEEP_NS. Keeps `errno`.
static void wait_unmanaged(ModuleSlot slot) {
    int saved_errno = errno;
    scalanative_GC_set_mutator_thread_state(UNMANAGED);
    int yields = 0;
    long sleep = FIRST_SLEEP_NS;
    while ((uintptr_t)atomic_load_explicit(slot, memory_order_acquire) & CONSTRUCTING) {
        if (yields < YIELDS) {
            yields++;
            sched_yield();
            continue;
        }
        struct timespec pause = {0, sleep};
        nanosleep(&pause, 0);
        sleep = sleep * 2 < LONGEST_SLEEP_NS ? sleep * 2 : LONGEST_SLEEP_NS;
    }
    scalanative_GC_set_mutator_thread_state(MANAGED);
    errno = saved_errno;
}

// Returns the module of `slot`, of class `class_info`, once its construction on another thread
// ends; throws NoClassDefFoundError if the constructor threw. A virtual thread waits here, pinned
// to its carrier, and enters Scala Native's wait only for the error.
void **scalanative_awaitForInitialization(ModuleSlot slot, void *class_info) {
    if (in_virtual_thread()) {
        wait_unmanaged(slot);
        void **module = atomic_load_explicit(slot, memory_order_acquire);
        if (*module == class_info)
            return module;
    }
    return scivolo_aot_await_module(slot, class_info);
}

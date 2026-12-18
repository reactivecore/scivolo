// A thread's start and end, and its stops for the collector, in executables with
// multithreading.
#include "state.h"
#include <errno.h>
#include <pthread.h>
#include <signal.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdlib.h>

typedef void scan_fn(void *ctx, void *low, void *high);
bool scalanative_GC_add_root_provider(void (*provider)(void *, scan_fn *, void *), void *data);
void scalanative_GC_set_mutator_thread_state(int state);
void scalanative_GC_yield(void);
int scalanative_threads_init_begin(bool library);
void scivolo_GC_switch_stack(void *low, void *high);
void scivolo_aot_thread_stack(char **low, char **high);
void scivolo_aot_stack_init(char *low, char *high);
void scivolo_aot_stack_close(void);
_Noreturn void scivolo_aot_stop(void);

// `GC_MutatorThreadState_Managed` of ScalaNativeGC.h.
#define MANAGED 0

// The state of a thread other than main while it is a collector root: an entry of the list
// `rooted` and the value of `exit_key` on its thread.
typedef struct Rooted {
    scivolo_aot_state_t *state;
    void *signal_stack;
    struct Rooted *previous, *next;
} Rooted;

static pthread_mutex_t rooted_lock = PTHREAD_MUTEX_INITIALIZER;
static Rooted *rooted;
static pthread_key_t exit_key;

// Scans the state of each thread of `rooted` for the collector.
static void scan_rooted(void *data, scan_fn *scan, void *ctx) {
    pthread_mutex_lock(&rooted_lock);
    for (Rooted *entry = rooted; entry != 0; entry = entry->next)
        scan(ctx, entry->state, entry->state + 1);
    pthread_mutex_unlock(&rooted_lock);
}

// Removes `entry` from `rooted` and frees it.
static void unroot(Rooted *entry) {
    pthread_mutex_lock(&rooted_lock);
    if (entry->previous != 0)
        entry->previous->next = entry->next;
    else
        rooted = entry->next;
    if (entry->next != 0)
        entry->next->previous = entry->previous;
    pthread_mutex_unlock(&rooted_lock);
    free(entry);
}

// Ends a thread that did not call scalanative_StackOverflowGuards_close, one C created: removes
// its state from the roots and frees its signal stack. On Linux it also marks the state as not
// set up, so that Scala code a later destructor calls sets it up again; elsewhere it reads and
// writes no thread-local variable.
static void on_thread_exit(void *entry) {
    void *signal_stack = ((Rooted *)entry)->signal_stack;
    unroot(entry);
    stack_t off = {.ss_sp = 0, .ss_size = 0, .ss_flags = SS_DISABLE};
    sigaltstack(&off, 0);
    free(signal_stack);
#ifdef __linux__
    scivolo_aot_state.stack_high = 0;
#endif
}

// Prepares the runtime for threads, on the main thread before the collector starts.
void scivolo_aot_threads_init(void) {
    if (pthread_key_create(&exit_key, on_thread_exit) != 0 ||
        !scalanative_GC_add_root_provider(scan_rooted, 0) || scalanative_threads_init_begin(false) != 0)
        scivolo_aot_stop();
}

// Sets up a thread at its first entry into compiled code: its stack bounds, limit and signal
// stack, and its state as a collector root until the thread ends.
void scivolo_aot_thread_enter(void) {
    char *low, *high;
    scivolo_aot_thread_stack(&low, &high);
    scivolo_aot_stack_init(low, high);
    Rooted *entry = malloc(sizeof *entry);
    if (entry == 0)
        scivolo_aot_stop();
    *entry = (Rooted){&scivolo_aot_state, scivolo_aot_state.signal_stack, 0, 0};
    pthread_mutex_lock(&rooted_lock);
    entry->next = rooted;
    if (rooted != 0)
        rooted->previous = entry;
    rooted = entry;
    pthread_mutex_unlock(&rooted_lock);
    pthread_setspecific(exit_key, entry);
}

// Gives the collector the bounds of the calling thread's stack.
void scalanative_setupCurrentThreadInfo(void *stack_bottom, int32_t stack_size, bool main) {
    if (!main)
        scivolo_GC_switch_stack(scivolo_aot_state.stack_low, scivolo_aot_state.stack_high);
}

// Marks the calling thread as one Scala code started; its stack guards are set up at its first
// entry (scivolo_aot_thread_enter).
void scalanative_StackOverflowGuards_setup(int main) { scivolo_aot_state.scala_thread = 1; }
void scalanative_StackOverflowGuards_reset(void) {}

// The overflows Scala Native's fault handler records for Scala code to throw
// (stackOverflowGuards.h); compiled code checks its stack itself, so it stays 0.
_Atomic int32_t scalanative_StackOverflowGuards_pendingCount;

// Undoes scivolo_aot_thread_enter when a thread Scala started ends; called once by the thread's
// Scala code and again by the collector's thread end.
void scalanative_StackOverflowGuards_close(void) {
    if (scivolo_aot_state.stack_high == 0 || scivolo_aot_state.main_thread)
        return;
    Rooted *entry = pthread_getspecific(exit_key);
    pthread_setspecific(exit_key, 0);
    unroot(entry);
    scivolo_aot_stack_close();
}

// Waits for a running collection to end, `errno` unchanged; the poll of compiled code calls it.
void scivolo_aot_gc_yield(void) {
    int saved = errno;
    scalanative_GC_yield();
    errno = saved;
}

// Waits for a running collection to end and takes part in collections again after a blocking call,
// `errno` unchanged.
void scivolo_aot_blocking_leave(void) {
    int saved = errno;
    scalanative_GC_yield();
    scalanative_GC_set_mutator_thread_state(MANAGED);
    errno = saved;
}

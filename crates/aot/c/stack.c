// Stack overflow: the limit compiled functions compare their stack pointer with on entry, and a
// SIGSEGV handler on an alternate stack per thread for an overflow past it, which stops the
// program.
#define _GNU_SOURCE
#include "state.h"
#include <pthread.h>
#include <signal.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

#define MARGIN (512 * 1024)
#define GUARD (1024 * 1024)
#define ALTERNATE (64 * 1024)

static struct sigaction previous_segv, previous_bus;

static void fatal(const char *text) {
    write(2, text, strlen(text));
    _exit(1);
}

#ifdef SCALANATIVE_MULTITHREADING_ENABLED
// The state of each thread with stack bounds, for the fault handler.
static pthread_key_t state_key;

static scivolo_aot_state_t *fault_state(void) { return pthread_getspecific(state_key); }
#else
static scivolo_aot_state_t *fault_state(void) { return &scivolo_aot_state; }
#endif

// The space below `stack_limit` for code that runs out of stack: a quarter of the stack, at most
// MARGIN.
static size_t margin(const scivolo_aot_state_t *state) {
    size_t size = (size_t)(state->stack_high - state->stack_low);
    return size / 4 < MARGIN ? size / 4 : MARGIN;
}

static void on_fault(int sig, siginfo_t *info, void *context) {
    scivolo_aot_state_t *state = fault_state();
    char *addr = info->si_addr;
    if (state != 0 && state->stack_low != 0 && addr >= state->stack_low - GUARD &&
        addr < state->stack_low + margin(state)) {
        if (state->main_thread)
            fatal("Exception in thread \"main\" java.lang.StackOverflowError\n");
        fatal("java.lang.StackOverflowError in C code on a thread other than main\n");
    }
    struct sigaction *previous = sig == SIGSEGV ? &previous_segv : &previous_bus;
    if (previous->sa_handler == SIG_DFL || previous->sa_handler == SIG_IGN) {
        signal(sig, SIG_DFL);
        raise(sig);
        return;
    }
    if (previous->sa_flags & SA_SIGINFO)
        previous->sa_sigaction(sig, info, context);
    else
        previous->sa_handler(sig);
}

// Installs the fault handler of every thread; called once, before a second thread starts.
void scivolo_aot_fault_init(void) {
#ifdef SCALANATIVE_MULTITHREADING_ENABLED
    pthread_key_create(&state_key, 0);
#endif
    struct sigaction sa;
    memset(&sa, 0, sizeof sa);
    sa.sa_sigaction = on_fault;
    sa.sa_flags = SA_SIGINFO | SA_ONSTACK;
    sigemptyset(&sa.sa_mask);
    sigaction(SIGSEGV, &sa, &previous_segv);
    sigaction(SIGBUS, &sa, &previous_bus);
}

// Writes the bounds of the calling thread's stack to `low` and `high`.
void scivolo_aot_thread_stack(char **low, char **high) {
#ifdef __APPLE__
    *high = pthread_get_stackaddr_np(pthread_self());
    *low = *high - pthread_get_stacksize_np(pthread_self());
#else
    pthread_attr_t attr;
    void *addr;
    size_t size;
    pthread_getattr_np(pthread_self(), &attr);
    pthread_attr_getstack(&attr, &addr, &size);
    pthread_attr_destroy(&attr);
    *low = addr;
    *high = *low + size;
#endif
}

// Sets the calling thread's stack bounds to `low` and `high`, its limit, and its signal stack.
void scivolo_aot_stack_init(char *low, char *high) {
    scivolo_aot_state_t *state = &scivolo_aot_state;
    state->stack_low = low;
    state->stack_high = high;
    state->stack_limit = low + margin(state);
    size_t size = SIGSTKSZ > ALTERNATE ? SIGSTKSZ : ALTERNATE;
    state->signal_stack = malloc(size);
    stack_t ss = {.ss_sp = state->signal_stack, .ss_size = size, .ss_flags = 0};
    sigaltstack(&ss, 0);
#ifdef SCALANATIVE_MULTITHREADING_ENABLED
    pthread_setspecific(state_key, state);
#endif
}

#ifdef SCALANATIVE_MULTITHREADING_ENABLED
void scivolo_GC_running_stack(void **low, void **high);

// Sets the calling thread's stack bounds and limit to those of the stack it runs on when they are
// another stack's: a continuation's or the thread's own, which delimcc_oneshot.c keeps in the
// collector's bounds of the thread.
void scivolo_aot_stack_sync(void) {
    scivolo_aot_state_t *state = &scivolo_aot_state;
    char *sp = __builtin_frame_address(0);
    if (sp >= state->stack_low && sp < state->stack_high)
        return;
    void *low, *high;
    scivolo_GC_running_stack(&low, &high);
    if (low == 0 || sp < (char *)low || sp >= (char *)high)
        return;
    state->stack_low = low;
    state->stack_high = high;
    state->stack_limit = low + margin(state);
}
#endif

// Removes the calling thread's stack bounds, limit and signal stack, when the thread ends.
void scivolo_aot_stack_close(void) {
    scivolo_aot_state_t *state = &scivolo_aot_state;
#ifdef SCALANATIVE_MULTITHREADING_ENABLED
    pthread_setspecific(state_key, 0);
#endif
    stack_t off = {.ss_sp = 0, .ss_size = 0, .ss_flags = SS_DISABLE};
    sigaltstack(&off, 0);
    free(state->signal_stack);
    state->signal_stack = 0;
    state->stack_low = state->stack_high = state->stack_limit = 0;
}

// Lets the code that constructs a StackOverflowError use the stack's reserve, a quarter of the
// margin (`open`), or restores the limit; an overflow while constructing one stops the program,
// as in the VM.
void scivolo_aot_stack_reserve(int8_t open) {
    scivolo_aot_state_t *state = &scivolo_aot_state;
    if (!open) {
        state->stack_limit = state->saved_limit;
        state->overflowing = 0;
        return;
    }
    if (state->overflowing)
        fatal("scivolo-aot: stack overflow while throwing StackOverflowError\n");
    state->overflowing = 1;
    state->saved_limit = state->stack_limit;
    state->stack_limit = state->stack_low + margin(state) / 4;
}

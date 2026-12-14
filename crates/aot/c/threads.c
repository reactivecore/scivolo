// What Scala Native's threads and monitors call, for executables with multithreading only.
#define _GNU_SOURCE
#include <dlfcn.h>

void scalanative_GC_add_roots(void *low, void *high);

// Called when `object` gets a monitor, which its lock word then points to: makes the lock word a
// collector root if the object is static data (a class, a string constant), which the collector
// does not scan.
void scalanative_register_object_roots(void *object) {
    Dl_info image;
    if (dladdr(object, &image) == 0)
        return;
    void **lock_word = (void **)((char *)object + LOCK_WORD);
    scalanative_GC_add_roots(lock_word, lock_word + 1);
}

// Whether C code called the running Scala code: 1 keeps a virtual thread, which executables do not
// have, on its OS thread.
int scalanative_in_managed_scope(void) { return 0; }

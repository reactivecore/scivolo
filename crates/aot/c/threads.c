// What Scala Native's threads and monitors call, for executables with multithreading only.
#include <stdbool.h>

void scalanative_GC_add_roots(void *low, void *high);
bool scivolo_GC_in_heap(void *address);

// Called when `object` gets a monitor, which its lock word then points to: makes the lock word a
// collector root if the object lies outside the collector's heap (a class, a string constant).
void scalanative_register_object_roots(void *object) {
    if (scivolo_GC_in_heap(object))
        return;
    void **lock_word = (void **)((char *)object + LOCK_WORD);
    scalanative_GC_add_roots(lock_word, lock_word + 1);
}

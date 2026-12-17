#include <pthread.h>
#include <stdio.h>

int scivolo_thrower(int x);
void scivolo_note(int x);

int rv_via_c(int x) {
  int r = scivolo_thrower(x);
  printf("C after thrower: %d\n", r);
  fflush(stdout);
  scivolo_note(r);
  return r + 1000;
}

static void *throw_on_thread(void *arg) {
  scivolo_thrower(*(int *)arg);
  return NULL;
}

int rv_on_thread(int x) {
  pthread_t thread;
  pthread_create(&thread, NULL, throw_on_thread, &x);
  pthread_join(thread, NULL);
  return 0;
}

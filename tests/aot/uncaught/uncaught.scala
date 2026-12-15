// An exception no code on a second thread catches, in an executable built with `--multithreading`:
// its trace goes to stderr and the main thread goes on.
def fail(): Unit = throw new RuntimeException("boom")

@main def uncaught(): Unit =
  val t = new Thread(() => fail())
  t.start()
  t.join()
  println("main goes on")

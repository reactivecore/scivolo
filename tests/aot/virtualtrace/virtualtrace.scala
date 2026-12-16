// The stack traces of exceptions created in a virtual thread and in main, by method.
def alpha(depth: Int): Array[StackTraceElement] =
  if depth == 0 then new Exception().getStackTrace else alpha(depth - 1)

def show(trace: Array[StackTraceElement]): Unit =
  trace.foreach(e => println(s"${e.getClassName} ${e.getMethodName}"))

@main def virtualtrace(): Unit =
  var trace = Array.empty[StackTraceElement]
  Thread.ofVirtual().start(() => trace = alpha(3)).join()
  show(trace)
  println("main:")
  show(alpha(3))

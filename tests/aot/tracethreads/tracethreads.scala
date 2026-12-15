// Stack traces taken on two threads at once, each through methods of its own, in an executable
// built with `--multithreading`.
def alpha(depth: Int): Array[StackTraceElement] =
  if depth == 0 then new Exception().getStackTrace else alpha(depth - 1)

def beta(depth: Int): Array[StackTraceElement] =
  if depth == 0 then new Exception().getStackTrace else beta(depth - 1)

/** Counts the traces of `rounds` taken through `take` that lack `own` or name `other`. */
def wrongTraces(rounds: Int, own: String, other: String)(take: Int => Array[StackTraceElement]): Int =
  var wrong = 0
  var i = 0
  while i < rounds do
    val methods = take(i % 7).map(_.getMethodName)
    if !methods.contains(own) || methods.contains(other) then wrong += 1
    i += 1
  wrong

@main def tracethreads(): Unit =
  println(wrongTraces(10, "alpha", "beta")(alpha))
  val counts = new Array[Int](2)
  val threads = Array(
    new Thread(() => counts(0) = wrongTraces(2000, "alpha", "beta")(alpha)),
    new Thread(() => counts(1) = wrongTraces(2000, "beta", "alpha")(beta))
  )
  threads.foreach(_.start())
  threads.foreach(_.join())
  println(s"wrong traces: ${counts.mkString(" ")}")

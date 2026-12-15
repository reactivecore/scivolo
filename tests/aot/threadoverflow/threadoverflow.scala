// StackOverflowError on threads other than main, also with a small stack and twice on one thread,
// in an executable built with `--multithreading`.
def down(n: Int): Int = if n == 0 then 0 else 1 + down(n - 1)

def overflow(): String =
  try s"no overflow: ${down(Int.MaxValue)}"
  catch case _: StackOverflowError => "StackOverflowError"

def onThread(stackSize: Long): String =
  var result = ""
  val t = new Thread(null, () => result = overflow() + ", " + overflow(), "overflowing", stackSize)
  t.start()
  t.join()
  result

@main def threadoverflow(): Unit =
  println(overflow())
  println(onThread(0))
  println(onThread(64 * 1024))
  println(onThread(256 * 1024))
  println(onThread(8 * 1024 * 1024))
  println(overflow())

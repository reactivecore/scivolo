// Recursion in a virtual thread to a depth that Scala Native's virtual thread stack holds, then a
// StackOverflowError past it. With argument `probe`, prints the deepest recursion that completes.
def down(n: Int): Int = if n == 0 then 0 else down(n - 1) * 3 + 1

/** Whether `down(depth)` returns in a new virtual thread, or throws StackOverflowError. */
def completes(depth: Int): Boolean =
  var ok = false
  val t = Thread.ofVirtual().start { () =>
    ok =
      try
        down(depth)
        true
      catch case _: StackOverflowError => false
  }
  t.join()
  ok

/** The deepest recursion that completes in a virtual thread. */
def deepest(): Int =
  var (lo, hi) = (0, 1 << 24)
  while hi - lo > 1 do
    val mid = (lo + hi) / 2
    if completes(mid) then lo = mid else hi = mid
  lo

/** Below the 30 688 of Scala Native 0.5.13 (`virtualdepth probe` built by it, macOS arm64). */
val Depth = 30000

@main def virtualdepth(args: String*): Unit =
  if args.contains("probe") then println(deepest())
  else
    println(s"depth $Depth: ${completes(Depth)}")
    println(s"overflow: ${!completes(1 << 24)}")

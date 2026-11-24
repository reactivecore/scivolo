//> using options -Yexplicit-nulls

object Traces:
  def isEmpty(run: Run): Boolean = run.trace == null

  def size(run: Run): Int =
    val maybe = run.maybe
    if maybe == null then 0 else maybe.size

  type Trace = List[Int]

object unitaliases:
  def main(args: Array[String]): Unit =
    val run = Run()
    println(Traces.isEmpty(run))
    println(Traces.size(run))
    run.maybe = null
    println(Traces.size(run))

//> using options -Yexplicit-nulls

class Run:
  var trace: Traces.Trace = List(1, 2)
  var maybe: Traces.Trace | Null = List(3)

object Traces:
  type Trace = List[Int]

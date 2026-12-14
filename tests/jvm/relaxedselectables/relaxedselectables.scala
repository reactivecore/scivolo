trait Relaxed extends Selectable.WithoutPreciseParameterTypes:
  def applyDynamic(name: String, paramTypes: Class[?]*)(args: Any*): Any =
    println(s"$name${args.mkString("(", ", ", ")")}")

class Sink[A] extends Relaxed:
  def put(x: A): Any = "direct"
  def keep(x: A): Any = "direct"

class IntSink extends Sink[Int]

type Putter = Relaxed { def put(x: String): Any }

object Test:
  def main(args: Array[String]): Unit =
    val sink = new Sink[String]
    val refined: Relaxed { def put(x: String): Any } = sink
    refined.put("a")
    val inherited: Relaxed { def put(x: Int): Any } = new IntSink
    inherited.put(1)
    val aliased: Putter { def keep(x: String): Any } = sink
    aliased.put("b")
    aliased.keep("c")

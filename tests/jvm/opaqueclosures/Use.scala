import Loop.Exit

inline def printing: Exit => Unit = e => println(e)
inline def nested(inline op: Exit => Unit): Unit = Loop.twice(op)

object Use:
  def context(): Unit = Loop.context { Loop.exit() }
  def plain(): Unit = println(Loop.plain(e => Loop.plus(e, 1)))
  def sum(): Unit = println(Loop.sum(e => e.value * 2))
  def add(): Unit = println(Loop.add(e => e))
  def poly(): Unit = println(Loop.poly([T] => (t: T, e: Exit) => { println(e); t }))
  def byNameFunction(): Unit = Loop.byNameFunction(e => { println(e); println(e) })
  def value(): Unit = Loop.value(e => println(e))
  def typed(): Unit = Loop.twice((e => println(e)): Exit => Unit)
  def inlined(): Unit = Loop.twice(printing)
  def viaInline(): Unit = nested(e => println(e.value))
  def block(): Unit = Loop.twice { val k = 1; e => println(e.value + k) }
  def effect(): Unit = Loop.twice { println("effect"); e => println(e) }
  def reference(f: Exit => Unit): Unit = Loop.twice(f)
  def list(): Unit = println(Loop.list(l => l.reverse))
  def main(args: Array[String]): Unit =
    context(); plain(); sum(); add(); poly(); byNameFunction(); value()
    typed(); inlined(); viaInline(); block(); effect(); reference(e => println(e)); list()

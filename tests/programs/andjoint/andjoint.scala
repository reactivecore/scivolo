trait Box { type A; def get: A }
trait Other { type A <: String }
class Both extends Box with Other { type A = String; def get: String = "hello" }

trait Run { type R <: Runnable; def get: R }
trait Close { type R <: AutoCloseable }
trait Low { type L >: String }
trait High { type L >: Integer }
class Res(name: String) extends Runnable with AutoCloseable {
  def run(): Unit = println(s"run $name")
  def close(): Unit = println(s"close $name")
}
class Shut extends Run with Close { type R = Res; def get: Res = Res("shut") }
class LowHigh extends Low with High { type L = Any }
trait User { self: Run & Close =>
  def use: R = { get.run(); get.close(); get }
}
class Used extends Shut with User

object andjoint {
  def m[T <: Box & Other](t: T): Int = t.get.length
  def use[T <: Run & Close](t: T): t.R = { t.get.run(); t.get.close(); t.get }
  def flip[T <: Close & Run](t: T): t.R = { t.get.close(); t.get }
  def lows[T <: Low & High](t: T): List[t.L] = List[t.L]("s", Integer.valueOf(1))
  def main(args: Array[String]): Unit = {
    println(m(Both()))
    val r: Res = use(Shut())
    r.run()
    flip(Shut()).run()
    println(lows(LowHigh()))
    Used().use.close()
  }
}

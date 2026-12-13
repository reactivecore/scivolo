// The setters of `var` parameters and members implement declared ones of other erased types.

trait Named[T]:
  def id: T
  def id_=(x: T): Unit

trait Counted:
  def n: Int
  def n_=(x: Int): Any

trait Slot[T]:
  var id: T

class Meters(val value: Int) extends AnyVal

class ByString(var id: String) extends Named[String]
class Of[U <: String](var id: U) extends Named[U], Counted { var n = 0 }
class InMeters(var id: Meters) extends Named[Meters]
class Counter(var n: Int) extends Counted
class Base(var id: String)
class Derived extends Base("base"), Named[String]
class Slotted(var id: String) extends Slot[String]

@main def Paramsetters(): Unit =
  for named <- List[Named[String]](ByString("a"), Of("b"), Derived()) do
    named.id = "set " + named.id
    println(named.id)

  val meters: Named[Meters] = InMeters(Meters(1))
  meters.id = Meters(2)
  println(meters.id.value)

  val counter: Counted = Counter(1)
  println(counter.n_=(3))
  println(counter.n)

  val slot: Slot[String] = Slotted("a")
  slot.id = "slot"
  println(slot.id)

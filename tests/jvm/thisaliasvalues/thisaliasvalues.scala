/** Opaque types of values whose type is below `this.type` through an alias, a refinement or a bound. */
class Show[A](val name: String)
trait Low { given low: [A] => Show[A] = Show("low") }
object Show extends Low { given int: Show[Int] = Show("int") }

trait Z { type Me <: Z; val me: Me }

class K extends Z:
  opaque type T = Int
  type Me = this.type
  type Same[X] = X & this.type
  val v: T = 1
  val me: Me = this
  val both: K & Me = this
  val same: Same[K] = this
  val refined: this.type { type Q = Int } = this.asInstanceOf
  val marked: (this.type @unchecked) & K = this
  val other: K = this

  def sum: Int = me.v + me.me.v + both.v + same.v + refined.v + marked.v
  def bounded[A <: this.type](x: A): Int = x.v
  def boundedSame[A <: Same[K]](x: A): Int = { val y = x; y.v }
  def member(z: Z { type Me = K.this.type }): Int = z.me.v
  def shown: List[String] = List(
    summon[Show[me.T]].name,
    summon[Show[both.T]].name,
    summon[Show[same.T]].name,
    summon[Show[refined.T]].name,
    summon[Show[other.T]].name
  )

class Sub extends K:
  def shownInSub: List[String] = List(summon[Show[me.T]].name, summon[Show[both.T]].name)

object Main:
  def main(args: Array[String]): Unit =
    val k = Sub()
    println(k.sum)
    println(k.bounded(k) + k.boundedSame(k) + k.member(k))
    println(k.shown)
    println(k.shownInSub)
    println(summon[Show[k.both.T]].name)

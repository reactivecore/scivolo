// Operations of `compiletime.ops.any` in value types, givens and names, and members of tuples
// whose type such an operation or a match type gives.
import compiletime.ops.any.*
import compiletime.ops.int.+

trait Show[T]:
  def s: String
trait Low:
  given any: [T] => Show[T] { def s = "any" }
object Show extends Low:
  given one: [T] => (ToString[T] =:= "1") => Show[T] { def s = "one" }

trait Kind[T]:
  def s: String
trait LowKind:
  given other: [T] => Kind[T] { def s = "other" }
object Kind extends LowKind:
  given const: [T] => (IsConst[T] =:= true) => Kind[T] { def s = "const" }

def isSingleton[T](using ev: T <:< Singleton = null): Boolean = ev != null

@main def anyops(): Unit =
  val a: ToString[1] = "1"
  val b: IsConst[1] = true
  val c: ToString[1.5] = "1.5"
  val d: ToString[1e10f] = "1.0E10"
  val e: "a" == "a" = true
  val f: 'a' != 'b' = true
  println((a, b, c, d, e, f))
  println((summon[Show[1]].s, summon[Show[2]].s))
  println((summon[Kind[1]].s, summon[Kind[Int]].s))

  val t85: Int = 5
  val t86: t85.type = t85
  println((isSingleton[t85.type + t86.type], isSingleton[Int + 1]))

  val p = (name = "x", age = 3)
  println((p ++ (z = 3)).z)
  println((p.take(1).name, p.drop(1).age, p.reverse.age, p.init.name))
  println(((1, 2) ++ (3, 4))._3)

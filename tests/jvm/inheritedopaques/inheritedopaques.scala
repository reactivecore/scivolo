// Inline givens of an object that inherits an opaque type, found in the search from an expansion:
// they are found, and win over a more general given.
import scala.compiletime.*
import scala.compiletime.testing.typeChecks
import scala.deriving.Mirror
import scala.util.NotGiven

trait Refined[A, C] { self =>
  type T
  def label: String
  inline given Refined.Proof[T] with { type Base = A; type Constraint = C; val ops: Refined[A, C] = self }
  transparent inline given Show[T] = new Show[T] { def show = "shown " + self.label }
}
object Refined {
  trait Proof[T] {
    type Base
    type Constraint
    type Iron = Base & Tag[Constraint]
    def ops: Refined[Base, Constraint]
  }
}
trait Tag[C]
trait RefinedType[A, C] extends Refined[A, C] { override opaque type T = A & Tag[C] }
trait RefinedSubtype[A, C] extends Refined[A, C] { override opaque type T <: A = A }

trait Positive
trait Constraint[A, C] { inline def test(inline a: A): Boolean }
object Constraint {
  class IsPositive extends Constraint[Int, Positive] { inline def test(inline a: Int): Boolean = a > 0 }
  class IsText extends Constraint[String, Positive] { inline def test(inline a: String): Boolean = a != "" }
  inline given IsPositive = new IsPositive
  inline given IsText = new IsText
}
class Runtime[A, C](val test: A => Boolean)
object Runtime {
  inline given derived: [A, C] => (inline c: Constraint[A, C]) => Runtime[A, C] =
    new Runtime[A, C](a => c.test(a))
}

trait Show[A] { def show: String }
object Show { given any: [A] => Show[A] = new Show[A] { def show = "any" } }

trait Schema[A] { def name: String }
object Schema extends RefinedSchemas {
  given int: Schema[Int] = new Schema[Int] { def name = "int" }
  given string: Schema[String] = new Schema[String] { def name = "string" }
  given iron: [A, C] => (s: Schema[A], r: Runtime[A, C]) => Schema[A & Tag[C]] =
    new Schema[A & Tag[C]] { def name = s.name + " refined" }

  inline def names[M <: Tuple]: List[String] = inline erasedValue[M] match {
    case _: EmptyTuple => Nil
    case _: (h *: t)   => summonInline[Schema[h]].name :: names[t]
  }
  inline def derived[A](using m: Mirror.ProductOf[A]): Schema[A] = {
    val fields = names[m.MirroredElemTypes]
    new Schema[A] { def name = fields.mkString("(", ", ", ")") }
  }
}
trait RefinedSchemas extends AnySchema {
  given refined: [T] => (p: Refined.Proof[T], s: Schema[p.Iron]) => Schema[T] =
    new Schema[T] { def name = p.ops.label + " " + s.name }
}
trait AnySchema { given any: [T] => Schema[T] = new Schema[T] { def name = "any" } }

object Age extends RefinedType[Int, Positive] { def label = "age" }
object Name extends RefinedSubtype[String, Positive] { def label = "name" }
type Age = Age.T

case class Person(age: Age, nick: String) derives Schema

inline def schema[A]: String = summonInline[Schema[A]].name
inline def shown[A]: String = summonInline[Show[A]].show
inline def proof[A]: String = summonFrom { case p: Refined.Proof[A] => p.ops.label; case _ => "none" }
inline def unproven[A]: Boolean = summonFrom { case _: NotGiven[Refined.Proof[A]] => true; case _ => false }
inline def checks(inline code: String): Boolean = typeChecks(code)

@main def inheritedopaquesMain(): Unit = {
  println(summon[Schema[Person]].name)
  println(schema[Age] + ", " + schema[Name.T] + ", " + schema[List[Age]])
  println(proof[Age] + ", " + proof[Name.T] + ", " + proof[Int])
  println(shown[Age] + ", " + shown[Name.T] + ", " + shown[Int])
  println(List(unproven[Age], unproven[Int]))
  println(List(checks("summon[Refined.Proof[Age]]"), checks("summon[Refined.Proof[Int]]"), checks("1: Age")))
}

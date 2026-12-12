import scala.language.implicitConversions

trait Foo
given foo: Foo()
class Tag(val s: String)
given Tag = Tag("t")

implicit class LeadingFooOps(using Foo)(x: Any) { def foo3[A] = x }
implicit def leadingTag(using t: Tag)(i: Int): String = t.s + i

object Test:
  def a3 = "".foo3[Any]
  val s: String = 1
  def n = 2.length

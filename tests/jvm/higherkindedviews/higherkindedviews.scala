import scala.language.implicitConversions

class Text(val shown: String)

trait Values:
  implicit def value[A](a: A): Text = Text(s"value($a)")
object Views extends Values:
  implicit def values[A, C[X] <: Iterable[X]](c: C[A])(implicit view: A => Text): Text =
    Text(c.map(view(_).shown).mkString("values(", ",", ")"))

trait Json:
  def shown: String
object Json:
  def of(text: String): Json = new Json { def shown = text }
  implicit def written[A](a: A)(implicit writer: Writer[A]): Json = writer.write(a)
  implicit def sequence[A, F[_]](as: F[A])(implicit view: A => Json, items: F[A] => Seq[A]): Json =
    of(items(as).map(view(_).shown).mkString("{", ",", "}"))

trait Writer[A]:
  def write(a: A): Json
object Writer:
  given Writer[Int] = i => Json.of(i.toString)
  given [A, C[X] <: Seq[X]] => (writer: Writer[A]) => Writer[C[A]] = c =>
    Json.of(c.map(writer.write(_).shown).mkString("[", ",", "]"))

def text(text: Text): String =
  text.shown

def json(json: Json): String =
  json.shown

@main def higherkindedviews(): Unit =
  import Views.*
  println(text(List(1)))
  println(text(List(List("a", "b"))))
  println(text(Some(1)))
  println(json(Vector(1)))
  println(json(List(Vector(1), Vector(2, 3))))

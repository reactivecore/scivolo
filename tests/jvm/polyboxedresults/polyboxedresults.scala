class Box[A](val a: A)
trait Name[A] { def text: String }
object Name { given wild: [A] => Name[Box[? <: A]] = new Name[Box[? <: A]] { def text = "Box[?]" } }

def name[T](t: T)(using n: Name[T]): String = n.text
def one[X](f: [A] => A => X): X = f[Int](1)
def two[X](f: [A, B <: A] => (A, B) => X): X = f[Int, Int](1, 2)

@main def polyboxedresults(): Unit =
  println(name(one([A] => (x: A) => new Box(x))))
  println(name(one([A] => (x: A) => new Box[A](x))))
  println(name(two([A, B <: A] => (x: A, y: B) => new Box(x))))
  println(name(two([A, B <: A] => (x: A, y: B) => new Box(y))))
  println(one([A] => (x: A) => new Box(x)).a)

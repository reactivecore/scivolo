trait LowNames { given anything: Name[Any] = Name("Any") }
class Name[A](val text: String)
object Name extends LowNames {
  given int: Name[Int] = Name("Int")
  given string: Name[String] = Name("String")
  given nothing: Name[Nothing] = Name("Nothing")
  given nul: Name[Null] = Name("Null")
  given list: [A: Name] => Name[List[A]] = Name(s"List[${summon[Name[A]].text}]")
  given option: [A: Name] => Name[Option[A]] = Name(s"Option[${summon[Name[A]].text}]")
  given pair: [A: Name, B: Name] => Name[(A, B)] = Name(s"(${summon[Name[A]].text}, ${summon[Name[B]].text})")
  given function: [A: Name, B: Name] => Name[A => B] = Name(s"${summon[Name[A]].text} => ${summon[Name[B]].text}")
  given sink: [A: Name] => Name[Sink[A]] = Name(s"Sink[${summon[Name[A]].text}]")
}
class Sink[-A](val f: A => Any)
class Box[+A](val a: A)

/** The types inferred for the results of polymorphic function literals, shown by the givens and
  * overloads they select. */
object polyinferredresults {
  def one[X](f: [A <: Int] => A => X): X = f(1)
  def two[X](f: [A <: Int, B <: A] => (A, B) => X): X = f[Int, Int](1, 2)
  def nested[X](f: [A <: Int, B <: List[A]] => (A, B) => X): X = f[Int, List[Int]](1, List(2))
  def open[X](f: [A, B <: A] => (A, B) => X): X = f[Int, Int](1, 2)
  def range[X](f: [A >: Null <: String] => A => X): X = f[String]("s")
  def curried[X](f: [A <: Int] => A => [B <: A] => B => X): X = f(1)(2)

  def name[T](t: T)(using n: Name[T]): String = n.text
  def list(l: List[Int]): String = "of Int"
  def list(l: Any): String = "of Any"
  given Conversion[Int, Box[Int]] = Box(_)

  def main(args: Array[String]): Unit = {
    println(name(one([A <: Int] => (x: A) => List(x))))
    println(name(one([A <: Int] => (x: A) => Option(x))))
    println(name(one([A <: Int] => (x: A) => (x, List(x)))))
    println(name(one([A <: Int] => (x: A) => if x > 0 then List(x) else Nil)))
    println(name(one([A <: Int] => (x: A) => (s: String) => List(x))))
    println(list(one([A <: Int] => (x: A) => List(x).map(y => y))))
    println(list(one([A <: Int] => (x: A) => List(x))))
    println(name(two([A <: Int, B <: A] => (x: A, y: B) => List(y))))
    println(name(two([A <: Int, B <: A] => (x: A, y: B) => (x, y))))
    println(name(two([A <: Int, B <: A] => (x: A, y: B) => Sink((z: B) => z))))
    println(name(nested([A <: Int, B <: List[A]] => (x: A, y: B) => List(y))))
    println(name(open([A, B <: A] => (x: A, y: B) => List(y))))
    println(name(range([A >: Null <: String] => (x: A) => (y: A) => List(x))))
    println(name(curried([A <: Int] => (x: A) => [B <: A] => (y: B) => List(y))))
    val ints: List[Int] = one([A <: Int] => (x: A) => List(x))
    println(ints.sum + one([A <: Int] => (x: A) => List(x)).sum)
  }
}

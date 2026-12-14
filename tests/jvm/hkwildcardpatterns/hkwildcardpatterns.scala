class TypedMap[T <: AnyRef, K[_ <: T]](val map: Map[T, Set[Any]]):
  def keys: K[Nothing] | Null = null
  override def equals(other: Any) = other match
    case o: TypedMap[?, ?] => map == o.map
    case _                 => false

class Holder[F[_]](val v: Any):
  def get: F[Int] = v.asInstanceOf[F[Int]]
class Two[F[_, _], A](val v: A)

object Main:
  def test(x: Any): String = x match
    case h: Holder[?] => s"holder ${h.v} ${h.get}"
    case t: Two[?, ?] => s"two ${t.v}"
    case _            => "none"
  def is(x: Any): Boolean = x.isInstanceOf[Holder[?]]
  def typed(x: Holder[?]): Any = x.get
  def make: TypedMap[?, ?] = new TypedMap[String, List](Map.empty)
  def main(args: Array[String]): Unit =
    println(new TypedMap[String, List](Map("a" -> Set(1))) == new TypedMap[String, List](Map("a" -> Set(1))))
    println(test(Holder[List](List(1))))
    println(test(Two[Map, String]("x")))
    println(test(1))
    println(is(Holder[Option](None)))
    println(typed(Holder[Option](Some(2))))
    println(make.map)

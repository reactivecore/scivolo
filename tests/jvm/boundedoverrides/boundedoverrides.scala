abstract class M[K <: AnyRef, +V <: AnyRef]:
  def updated[V1 >: V <: AnyRef](k: K, v: V1): M[K, V1]
  def show: String

class More[K <: AnyRef, +V <: AnyRef](val b: List[AnyRef]) extends M[K, V]:
  def updated[V1 >: V <: AnyRef](k: K, v: V1): M[K, V] =
    if b.contains(k) then this else More(k :: b)
  def show = b.mkString(",")

@main def boundedoverrides =
  val m: M[String, String] = More[String, String](Nil)
  println(m.updated("a", "x").updated("b", "y").updated("a", "z").show)

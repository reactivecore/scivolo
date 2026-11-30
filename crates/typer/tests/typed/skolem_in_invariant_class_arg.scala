trait Fmt
trait Part[R]
trait Codec[L, H, CF <: Fmt] { def name: String }
case class PC[R, T](codec: Codec[List[Part[R]], T, ? <: Fmt])

def first(m: Map[String, PC[?, ?]]): String = {
  val codec = m("a").codec
  codec.name
}

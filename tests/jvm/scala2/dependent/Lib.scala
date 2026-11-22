package dependent

trait Rep[F] {
  type R
  def make(n: Int): R
  def show(r: R): String
}

object Rep {
  type Aux[F, R0] = Rep[F] { type R = R0 }

  implicit val intRep: Aux[Int, String] = new Rep[Int] {
    type R = String
    def make(n: Int): String = "r" + n
    def show(r: String): String = "<" + r + ">"
  }

  implicit def listRep[F](implicit rep: Rep[F]): Aux[List[F], List[rep.R]] = new Rep[List[F]] {
    type R = List[rep.R]
    def make(n: Int): List[rep.R] = List.fill(n)(rep.make(n))
    def show(r: List[rep.R]): String = r.map(rep.show).mkString(",")
  }
}

object Tag {
  def name: String = "tag"
}

object Aliases {
  val tag = Tag
}

object Lib {
  def tagged(t: Aliases.tag.type): String = t.name + "!"
  implicit def tagOps(t: Aliases.tag.type): TagOps = new TagOps(t.name)

  def make[F](n: Int)(implicit rep: Rep[F]): rep.R = rep.make(n)
  def twice(rep: Rep[Int])(x: rep.R): String = rep.show(x) + rep.show(x)
  def pair(a: Rep[Int], b: Rep[Int]): (a.R, b.R) = (a.make(1), b.make(2))
  def same(s: String): s.type = s
  def sized(x: { def size: Int; val name: String }): String = {
    import scala.language.reflectiveCalls
    x.name + x.size
  }
}

class TagOps(name: String) {
  def shout: String = name.toUpperCase
}

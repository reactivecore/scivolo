package p {
  type UnOption[T] = T match {
    case Option[x] => x
    case _         => T
  }
  trait Path[R, T] extends Selectable {
    final type Child[X] = T match {
      case Option[r] => Path[R, Option[X]]
      case _         => Path[R, X]
    }
    type Fields = NamedTuple.Map[NamedTuple.From[UnOption[T]], Child]
    def selectDynamic(name: String): Path[R, ?] = this.asInstanceOf[Path[R, ?]]
  }
  abstract class Base[K, T] {
    final type KeyPath = Path[T, K]
    def cols: Path[T, T] = ???
    def key: KeyPath
  }
}
import p.{Base, Path}
class T {
  case class C(id: Int, name: Option[String])
  object M extends Base[Int, C] {
    override def key: KeyPath = cols.id
  }
}

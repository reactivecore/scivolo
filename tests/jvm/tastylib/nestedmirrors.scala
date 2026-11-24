package p

object Refs {
  case class Plain(n: Int)
  object Inner {
    case class Deep(a: String)
  }
}

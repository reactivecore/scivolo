object WideTupleImplicits {
  trait Info[T]
  object Info {
    given Info[String] = new Info[String] {}
    given Info[Int] = new Info[Int] {}
  }

  trait Infos[T]
  object Infos {
    given forTuple[H, T <: Tuple](using h: Info[H], t: Infos[T]): Infos[H *: T] = new Infos[H *: T] {}
    given empty: Infos[EmptyTuple] = new Infos[EmptyTuple] {}
  }

  type W22 = (
      String, String, String, String, String, Int, Int, Int, Int, Int, String,
      String, String, String, String, String, Int, Int, Int, Int, Int, String
  )

  def wide = summon[Infos[W22]]
}

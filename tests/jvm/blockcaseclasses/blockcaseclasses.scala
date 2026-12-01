def in(body: => Any): Unit = println(body)

@main def blockcaseclasses =
  in:
    case class Group(v: Int, values: List[Int])
    Group(1, Nil).copy(values = List(2))
  in:
    case class Group(v: String, values: List[Int])
    Group("a", Nil).copy(values = List(3))
  {
    case class Pair(a: Int)
    println(Pair(1))
  }
  {
    case class Pair(a: String, b: Boolean)
    println(Pair("x", true))
  }
  {
    class Named
    object Named
    println(Named.getClass.getName.split('.').last)
  }
  {
    class Named
    println(new Named().getClass.getName.split('.').last)
  }

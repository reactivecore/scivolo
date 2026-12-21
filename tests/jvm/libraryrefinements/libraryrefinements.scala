import lib.*
@main def Test(): Unit =
  println(Dep.plain(new ListTag).head + 1)
  println(Dep.aliased(new ListTag).get + 1)
  println(Dep.pair(new ListTag)(2)._2 + 1)

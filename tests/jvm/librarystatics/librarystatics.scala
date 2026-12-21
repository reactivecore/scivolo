import lib.Task
@main def Test(): Unit =
  println(Task.base)
  Task.count = 3
  println(Task.count)
  println(Task.add(2))
  println(Task.same("s"))
  println(List(1, 2).map(Task.add))
  println(Task.plain(1))

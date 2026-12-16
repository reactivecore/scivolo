import scala.reflect.Selectable.reflectiveSelectable

class Box { def size: Int = 3 }

def sizeOr(b: Any, useIt: Boolean): Int = if useIt then b.asInstanceOf[{ def size: Int }].size else -1

@main def structuralcall(args: String*): Unit =
  println("before")
  println(sizeOr(new Box, args.nonEmpty))

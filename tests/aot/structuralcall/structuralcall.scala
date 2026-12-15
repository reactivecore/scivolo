import scala.reflect.Selectable.reflectiveSelectable

class Box { def size: Int = 3 }

def size(b: { def size: Int }): Int = b.size

@main def structuralcall(args: String*): Unit =
  println("before")
  if args.nonEmpty then println(size(new Box))

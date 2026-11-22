import scala.reflect.ClassTag

case class S[T](name: String, default: T, help: String = "", x: Int = 0)(val idx: Int)(using ct: ClassTag[T]):
  def show = s"$name $default $help $x $idx $ct"

def pre(n: String) = { println(s"pre $n"); "-" + n }
def publish[T](f: Int => S[T]): S[T] = { println("publish"); f(7) }

@main def liftedeta =
  println(publish(S(pre("a"), true, x = 3)).show)

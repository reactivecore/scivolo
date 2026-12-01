import scala.util.Random
import scala.util.chaining.*

def pipe[A, B](a: A)(f: A => B): B = f(a)

@main def closurehkvars =
  val random = new Random(1)
  println(pipe(List(3, 1, 2))(xs => random.shuffle(xs)).sorted)
  println(Vector(5, 4).pipe(random.shuffle).sorted)

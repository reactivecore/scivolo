trait Noisy {
  println("Noisy initialized")
  def size: Int = "abc".length
}

class Quiet extends Noisy

object Traitinit {
  def main(args: Array[String]): Unit = println(new Quiet().size)
}

abstract class Stub { outer =>
  type Self <: Stub { type Self <: outer.Self }
  def appendAll(names: List[String]): Self = names.foldLeft(self) { case (stub, name) => stub.append(name) }
  def append(name: String): Self
  def self: Self
}

class Named(val names: List[String]) extends Stub {
  type Self = Named
  def append(name: String): Named = new Named(name :: names)
  def self: Named = this
}

object Main:
  def main(args: Array[String]): Unit = println(new Named(Nil).appendAll(List("a", "b")).names)

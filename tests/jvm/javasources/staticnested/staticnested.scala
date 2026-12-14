// Types inferred from instances of Java's static nested classes as invariant arguments of Java
// methods, as in Pekko's `JacksonSerializerSpec`.
import java.util.Arrays
import Messages._

object Main:
  def main(args: Array[String]): Unit =
    val imported = Arrays.asList(new Simple("a"), new Simple("b"))
    println(new Many(imported).getAll)
    val selected = java.util.Collections.singletonList(new Messages.Simple("c"))
    println(new Messages.Many(selected).getAll)
    val first = new Many(imported).getAll.get(0)
    val again = Arrays.asList(first)
    println(new Many(again).getAll)
    val deep = Arrays.asList(new Simple.Deep, new Simple.Deep)
    println(Many.deep(deep))

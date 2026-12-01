//> using dep dev.zio::izumi-reflect:3.0.11
import izumi.reflect.Tag

object Main:
  trait Greeter
  def main(args: Array[String]): Unit =
    println(Tag[Greeter].tag.shortName)

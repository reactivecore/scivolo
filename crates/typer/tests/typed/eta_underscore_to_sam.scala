trait Encoder[A] extends Serializable:
  def encode(a: A): String

object Encoder:
  def instance[A](f: A => String): Encoder[A] = f.apply _

object Main:
  def main(args: Array[String]): Unit = println(Encoder.instance[Int](i => s"<$i>").encode(1))

import java.io.{ByteArrayInputStream, FilterInputStream, InputStream}

class Peek(s: InputStream) extends FilterInputStream(s):
  def inner: InputStream = in

object javaparamfields:
  def lazily(bytes: Array[Byte]): InputStream =
    new FilterInputStream(null) {
      override def read(): Int =
        if in == null then in = ByteArrayInputStream(bytes)
        super.read()
    }

  def main(args: Array[String]): Unit =
    println(Peek(ByteArrayInputStream(Array[Byte](7))).inner.read())
    val s = lazily(Array[Byte](8, 9))
    println(s.read())
    println(s.read())

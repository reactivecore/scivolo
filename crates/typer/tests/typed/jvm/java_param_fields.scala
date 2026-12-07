import java.io.{ByteArrayInputStream, FilterInputStream, FilterOutputStream, InputStream, OutputStream}

class Peek(s: InputStream) extends FilterInputStream(s) {
  def inner: InputStream = in
  class Nested { def outer: InputStream = in }
}

class Out(s: OutputStream) extends FilterOutputStream(s) {
  def inner: OutputStream = out
}

class Own(var count: Int) {
  def current: Int = count
}

object JavaParamFields {
  def lazily(bytes: Array[Byte]): InputStream =
    new FilterInputStream(null) {
      override def read(): Int = {
        if (in == null) in = new ByteArrayInputStream(bytes)
        super.read()
      }
    }
}

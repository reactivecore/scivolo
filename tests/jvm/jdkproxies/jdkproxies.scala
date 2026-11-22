import java.lang.StringBuilder

object Chars:
  def escaped(text: String): String =
    val b = StringBuilder(text.length + 16)
    var i = 0
    while i < text.length do
      add(b, text.charAt(i))
      i += 1
    b.getClass.getName + " " + b.toString
  private def add(b: StringBuilder, c: Char): Unit = b.append(c).append('.')
  def add(c: Char): String = c.toString

@main def jdkproxies = println(Chars.escaped("ab"))

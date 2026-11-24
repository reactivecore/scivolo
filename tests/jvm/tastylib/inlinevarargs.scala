object InlineVarargs:
  private def joined(parts: String*): String = parts.mkString(",")

  inline def both(a: String, b: String): String = joined(a, b)

  def count(xs: String*): Int = xs.length

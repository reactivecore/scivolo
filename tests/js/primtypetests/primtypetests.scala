object PrimTypeTests:
  def int(x: Int): String = x match
    case n: Int if n > 0 => s"int $n"
    case _ => "none"
  def long(x: Long): String = x match
    case n: Long => s"long $n"
  def double(x: Double): String = x match
    case n: Double => s"double $n"
  def float(x: Float): String = x match
    case n: Float => s"float $n"
  def char(x: Char): String = x match
    case n: Char => s"char $n"
  def byte(x: Byte): String = x match
    case n: Byte => s"byte $n"
  def short(x: Short): String = x match
    case n: Short => s"short $n"
  def boolean(x: Boolean): String = x match
    case n: Boolean => s"boolean $n"
  def unit(x: Unit): String = x match
    case n: Unit => s"unit $n"
  def unitAnyVal(x: Unit): String = x match
    case v: AnyVal => s"anyval $v"
  def mismatched(x: Int): String = x match
    case _: Long => "long"
    case _: Double => "double"
    case _ => "other"
  def fractional(x: Double): String = x match
    case _: Int => "int"
    case _ => "other"
  def any(x: Any): String = x match
    case i: Int => s"int $i"
    case l: Long => s"long $l"
    case d: Double => s"double $d"
    case c: Char => s"char $c"
    case z: Boolean => s"boolean $z"
    case u: Unit => s"unit $u"
    case _ => "other"
  def union(x: Int | String): String = x match
    case i: Int => s"int $i"
    case s: String => s"string $s"
  def generic[T](t: T): String = t match
    case _: Int => "int"
    case _: Double => "double"
    case _ => "other"
  def main(args: Array[String]): Unit =
    val k = args.length
    println(int(k)); println(int(k + 3)); println(long(k.toLong)); println(double(k + 0.5))
    println(float(k + 1.5f)); println(char(('a' + k).toChar)); println(byte(k.toByte))
    println(short(k.toShort)); println(boolean(k == 0)); println(unit(())); println(unitAnyVal(()))
    println(mismatched(k)); println(fractional(k.toDouble)); println(fractional(k + 0.5))
    println(any(k)); println(any(k.toLong)); println(any(k + 0.5)); println(any(2.0)); println(any('c'))
    println(any(k == 0)); println(any(())); println(any("s"))
    println(union(k)); println(union("s")); println(generic(k)); println(generic(1.5)); println(generic("s"))
    println(k.isInstanceOf[Int]); println(k.isInstanceOf[Long]); println(k.isInstanceOf[Double])
    println((k: Any).isInstanceOf[Int]); println((2.0: Any).isInstanceOf[Int])

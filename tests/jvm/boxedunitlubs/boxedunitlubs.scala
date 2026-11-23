import scala.runtime.BoxedUnit

object boxedunitlubs:
  def either(c: Boolean): String | BoxedUnit = if c then BoxedUnit.UNIT else "a"
  def inferred(c: Boolean) = if c then BoxedUnit.UNIT else new java.lang.StringBuilder("b")

  def main(args: Array[String]): Unit =
    val eithers: Array[String | BoxedUnit] = Array(either(true), either(false))
    println(eithers.getClass.getComponentType)
    val inferreds = Array(inferred(true), inferred(false))
    println(inferreds.getClass.getComponentType)
    println(eithers.mkString(","))
    println(inferreds.mkString(","))

import java.io._
import java.util.BitSet

object JdkViewedMembers {
  def main(args: Array[String]): Unit = {
    val r: FilterReader = new FilterReader(new StringReader("asdf")) {}
    println(r.read().toChar)
    r.close()

    val p = new java.util.Properties {
      override def propertyNames(): java.util.Enumeration[_] =
        java.util.Collections.emptyEnumeration[String]()
    }
    println(p.propertyNames().hasMoreElements())

    val bs = BitSet.valueOf(Array[Long](5L))
    println(bs)
    println(BitSet.valueOf(Array[Byte]()).isEmpty())
  }
}

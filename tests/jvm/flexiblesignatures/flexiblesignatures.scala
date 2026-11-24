//> using options -Yexplicit-nulls
import java.util.concurrent.ConcurrentHashMap

class Versions:
  private val known = {
    val m = ConcurrentHashMap.newKeySet[String]()
    m.add("1.0")
    m
  }
  def keys() = ConcurrentHashMap.newKeySet[Integer]()
  def has(v: String): Boolean = known.contains(v)

object Test:
  def main(args: Array[String]): Unit =
    val f = classOf[Versions].getDeclaredField("known")
    val m = classOf[Versions].getDeclaredMethod("keys")
    println(s"${Versions().has("1.0")} ${f.getGenericType}")
    println(m.getGenericReturnType)

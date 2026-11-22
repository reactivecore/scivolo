import java.util.concurrent.ConcurrentHashMap
import java.util.regex.Pattern

@main def jdknullary =
  val a = ConcurrentHashMap.newKeySet[String]()
  a.add("x")
  println(a)
  val b: java.util.Set[Integer] = ConcurrentHashMap.newKeySet()
  println(b.isEmpty)
  val p = Pattern.compile("a+")
  println(p.pattern)
  println(p.pattern())

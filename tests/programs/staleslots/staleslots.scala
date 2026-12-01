//> using scala 3.9.0
import java.lang.ref.WeakReference

class SelfReferring extends ClassValue[AnyRef] {
  protected def computeValue(cls: Class[?]): AnyRef = new Holder(this)
}
class Holder(val owner: ClassValue[AnyRef])

val Depth = 300
val Count = 500
val Rounds = 3

@noinline def weakValueOf(classValue: ClassValue[AnyRef]): WeakReference[AnyRef] =
  new WeakReference(classValue.get(classOf[String]))

@noinline def collect(): Unit = {
  Seq.fill(1000)(new Array[Byte](64))
  System.gc()
}

@noinline def survivors(refs: Array[WeakReference[AnyRef]]): Int = {
  collect(); collect(); collect()
  refs.count(_.get() ne null)
}

@noinline def late(depth: Int, refs: Array[WeakReference[AnyRef]]): Int = {
  val below = if (depth > 0) late(depth - 1, refs) else survivors(refs)
  val a0 = new Object; val a1 = new Object; val a2 = new Object; val a3 = new Object
  val a4 = new Object; val a5 = new Object; val a6 = new Object; val a7 = new Object
  val sum = a0.hashCode + a1.hashCode + a2.hashCode + a3.hashCode + a4.hashCode + a5.hashCode +
    a6.hashCode + a7.hashCode
  if (sum == 1) below + 1 else below
}

def made(): Array[WeakReference[AnyRef]] = {
  var result: Array[WeakReference[AnyRef]] = null
  val thread = new Thread(() => result = Array.fill(Count)(weakValueOf(new SelfReferring)))
  thread.start()
  thread.join()
  result
}

@main def staleslots(): Unit = {
  var total = 0
  for (_ <- 1 to Rounds) {
    System.gc()
    total += late(Depth, made())
  }
  println(s"under 1 % of the cycles survive: ${total * 100 < Rounds * Count}")
}

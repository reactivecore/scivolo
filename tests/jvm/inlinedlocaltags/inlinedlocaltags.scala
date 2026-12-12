import scala.reflect.{ClassTag, classTag}

inline def own: String =
  class Inner
  classTag[Inner].runtimeClass.getName

inline def arg(inline body: String): String = body

inline def byName(body: => String): String = body

object inlinedlocaltags:
  def main(args: Array[String]): Unit =
    println(own)
    println(arg {
      class A
      classTag[A].runtimeClass.getName
    })
    println(byName {
      class B
      classTag[Array[B]].runtimeClass.getName
    })
    println(byName {
      object C
      summon[ClassTag[C.type]].runtimeClass.getName
    })

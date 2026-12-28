import java.util.{Arrays, List as JList}

inline def chars(inline b: CharSequence*): JList[CharSequence] = Arrays.asList[CharSequence](b*)
inline def bound(b: CharSequence*): JList[CharSequence] = Arrays.asList[CharSequence](b*)
inline def anys(inline b: Any*): JList[Any] = Arrays.asList[Any](b*)
inline def generic[T](inline b: T*): JList[T] = Arrays.asList[T](b*)
inline def outer(inline b: CharSequence*): JList[CharSequence] = chars(b*)
inline def format(inline b: Any*): String = String.format("%s-%s", b*)
inline def seq(inline b: Any*): Seq[Any] = Seq(b*)
inline def count(inline b: Any*): Int = size(b*)

def size(b: Any*): Int = b.length

def stored(what: String, list: => JList[?]): Unit =
  val stored =
    try
      list.asInstanceOf[JList[Any]].set(0, new StringBuilder("q").underlying)
      "stored"
    catch case e: ArrayStoreException => e.toString
  println(s"$what: $stored")

def stores(strings: List[String], texts: Seq[CharSequence], array: Array[String], ints: List[Int]): Unit =
  stored("strings", chars(strings*))
  stored("texts", chars(texts*))
  stored("array", chars(array*))
  stored("bound strings", bound(strings*))
  stored("bound texts", bound(texts*))
  stored("bound array", bound(array*))
  stored("literal", chars("a", "b"))
  stored("literal texts", chars("a", new StringBuilder("b").underlying))
  stored("outer strings", outer(strings*))
  stored("outer array", outer(array*))
  stored("outer literal", outer("a"))
  stored("any strings", anys(strings*))
  stored("any ints", anys(ints*))
  stored("any int array", anys(Array(1, 2)*))
  stored("generic strings", generic(strings*))
  stored("generic texts", generic[CharSequence](strings*))
  stored("generic ints", generic(ints*))
  stored("direct strings", Arrays.asList[CharSequence](strings*))
  stored("option", chars(Option("p").toList*))
  stored("empty or strings", chars((if strings.isEmpty then Nil else strings)*))

def elements(strings: List[String], ints: List[Int], longs: Array[Long]): Unit =
  println((anys(ints*), anys(longs*), generic(longs*), generic(ints*)))
  println((format(ints*), format(longs*), format(strings*), format(1, 'c')))
  println((seq(ints*), seq(longs*).toList, seq(strings*), seq(longs*).sameElements(longs)))
  println((count(ints*), count(longs*), count(strings*), count()))

@main def inlinejavavarargs(): Unit =
  stores(List("p", "r"), List("p", "r"), Array("p", "r"), List(1, 2))
  elements(List("p", "r"), List(1, 2), Array(3L, 4L))

import java.util.{Arrays, Objects}

class Meters(val n: Int) extends AnyVal:
  override def toString = s"${n}m"

def formats(): Unit =
  val ints: Seq[Int] = List(1, 2)
  val chars = Vector('a', 'b')
  val mixed: Seq[Any] = Seq(1, "two", 3.5, 'c', null)
  val strings = List("x", "y")
  val longs: Array[Long] = Array(1L << 40, 2L)
  val words: Array[String] = Array("v", "w")
  val objects: Array[AnyRef] = Array("o", Integer.valueOf(9))
  println(String.format("%s-%s", ints*))
  println(String.format("%s-%s", chars*))
  println(String.format("%s-%s-%s-%s-%s", mixed*))
  println(String.format("%s-%s", strings*))
  println(String.format("%s-%s", longs*))
  println(String.format("%s-%s", words*))
  println(String.format("%s-%s", objects*))
  println(String.format("%05d|%x", List(42, 255)*))
  println(String.format("%s", Seq(Meters(3))*))
  println(String.format("none", Nil*))
  println("%s-%s".formatted(ints*))
  println(java.util.Formatter().format("%s-%s", ints*).format("%s%s", chars*))
  println(String.format("%s", ints))
  println(String.format("%s-%s", 1, 'c'))
  println("%s-%s".format(ints*))

def printed(): Unit =
  val ints: Seq[Int] = List(3, 4)
  System.out.printf("%s,%s%n", ints*)
  System.out.format("%s;%s%n", ints*)
  val text = java.io.StringWriter()
  val writer = java.io.PrintWriter(text)
  writer.printf("%s,%s", ints*)
  writer.format("|%s", List('z')*)
  writer.flush()
  println(text)

def others(): Unit =
  val ints: Seq[Int] = List(5, 6)
  println(Objects.hash(ints*) == Objects.hash(5, 6))
  println(Objects.hash(Array(5, 6)*) == Objects.hash(5, 6))
  println(Arrays.asList(ints*))
  println(Arrays.asList[Any](ints*))
  println(java.util.List.of(ints*))
  println(java.util.stream.Stream.of(ints*).count())
  val all = java.util.ArrayList[Any]()
  java.util.Collections.addAll(all, ints*)
  println(all)

class Lines extends System.Logger:
  def getName() = "lines"
  def isLoggable(level: System.Logger.Level) = true
  def log(level: System.Logger.Level, bundle: java.util.ResourceBundle, format: String, params: Object*): Unit =
    println(s"$level $format ${params.toList}")
  def log(level: System.Logger.Level, bundle: java.util.ResourceBundle, text: String, thrown: Throwable): Unit =
    println(s"$level $text $thrown")

def logged(): Unit =
  val ints: Seq[Int] = List(7, 8)
  val logger: System.Logger = Lines()
  logger.log(System.Logger.Level.INFO, "{0} {1}", 1, "b")
  logger.log(System.Logger.Level.INFO, "{0} {1}", ints*)
  logger.log(System.Logger.Level.INFO, null: java.util.ResourceBundle, "{0}", List('c')*)

@main def objectvarargs(): Unit =
  formats()
  printed()
  others()
  logged()

import java.util.{Map as JMap, Optional}
import java.util.function.{BiConsumer, Supplier, Predicate, Function as JF}
import java.util.stream.{Collectors, Stream}
import java.util.concurrent.{Callable, ForkJoinTask}
@main def javalibwildcards =
  val e: JMap.Entry[String, Integer] = JMap.entry("a", 1)
  val m: JMap[CharSequence, Number] = JMap.ofEntries(e)
  println(m)
  val f: JF[Object, Optional[String]] = o => Optional.of(o.toString + "!")
  val o: Optional[CharSequence] = Optional.of("z").flatMap(f)
  println(o)
  val any: BiConsumer[Object, Object] = (a, b) => println(s"any $a $b")
  val bc: BiConsumer[String, Integer] = (a, b) => println(a + b)
  bc.andThen(any).accept("k", 2)
  val sup: Supplier[String] = () => "s"
  val st: Stream[CharSequence] = Stream.generate(sup)
  println(st.limit(2).toList)
  val small: Predicate[Object] = _.toString.length < 3
  println(Stream.iterate[String]("", small, x => x + "i").toList)
  println(Stream.iterate[Integer](1, x => x * 2).limit(4).toList)
  val c: Callable[String] = () => "call"
  println(ForkJoinTask.adapt[CharSequence](c).invoke())
  val cnt = Collectors.counting[Object]()
  println(Stream.of("a", "b").collect(Collectors.teeing(cnt, Collectors.joining(), (n, s) => s"$n$s")))
  val ex: JF[String, Stream[String]] = s => Stream.of(s, s)
  println(Stream.of("a", "b").collect(Collectors.flatMapping(ex, Collectors.toList[CharSequence]())))

  val l = new java.util.ArrayList[String]()
  l.add("a"); l.add("b")
  println(String.join(",", l))
  println(String.join("-", "x", "y", "z"))
  println(String.join("-", java.util.List.of("p", "q")))
  val cs = new java.util.ArrayList[CharSequence]()
  cs.add("c"); cs.add(new StringBuilder("d").underlying)
  println(String.join("+", cs))
  println(String.join("+", Array[CharSequence]("e", "f")*))
  println(String.join("+", Seq("g", "h")*))

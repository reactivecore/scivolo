//> using scala 3.9.0
//> using dep org.scala-lang::scala3-repl:3.9.0

// Prints REPL transcripts (`scala> ` input, `     | ` continuation lines, `     |` an empty
// one) as dotty's REPL answers them, without colours, one fresh session per file; with `--write`,
// rewrites each file with its transcript instead.

import dotty.tools.repl.{ReplDriver, State}
import java.io.{ByteArrayOutputStream, PrintStream}
import java.nio.charset.StandardCharsets.UTF_8
import java.nio.file.{Files, Path}

val Prompt = "scala> "
val Continuation = "     |"
val Colour = "\u001b\\[[0-9;]*m"

def inputs(lines: List[String]): List[List[String]] = lines match
  case Nil => Nil
  case first :: rest if first.startsWith(Prompt) =>
    val (more, after) = rest.span(_.startsWith(Continuation))
    (first :: more) :: inputs(after)
  case _ :: rest => inputs(rest)

def text(line: String): String =
  if line.startsWith(Prompt) then line.stripPrefix(Prompt)
  else line.stripPrefix(Continuation).stripPrefix(" ")

def transcript(file: String): String =
  val answered = StringBuilder()
  val bytes = ByteArrayOutputStream()
  val out = PrintStream(bytes, true, UTF_8)
  val cp = System.getProperty("java.class.path")
  val driver = ReplDriver(Array("-classpath", cp, "-color:never"), out)
  var state: State = driver.initialState
  for input <- inputs(scala.io.Source.fromFile(file, "UTF-8").getLines().toList) do
    input.foreach(l => answered ++= l += '\n')
    state = Console.withOut(out)(driver.run(input.map(text).mkString("\n"))(using state))
    bytes.toString(UTF_8).linesIterator.map(_.replaceAll(Colour, "").replaceAll("\\s+$", "")).filter(_.nonEmpty)
      .foreach(l => answered ++= l += '\n')
    bytes.reset()
    answered += '\n'
  answered.toString

@main def oracle(args: String*): Unit =
  val write = args.contains("--write")
  val stdout = PrintStream(java.io.FileOutputStream(java.io.FileDescriptor.out), true, UTF_8)
  for file <- args.filter(_ != "--write") do
    val answered = transcript(file)
    if write then Files.writeString(Path.of(file), answered.stripSuffix("\n"), UTF_8)
    else stdout.print(s"== $file\n$answered")

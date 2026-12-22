//> using scala 3.9.0
//> using dep org.scala-lang::scala3-compiler:3.9.0

import dotty.tools.dotc.Driver
import dotty.tools.dotc.core.Contexts.Context
import dotty.tools.dotc.reporting.{Diagnostic, Reporter}
import java.nio.file.{Files, Path, Paths}
import scala.jdk.CollectionConverters.*

final class Collect extends Reporter:
  val rows = collection.mutable.ArrayBuffer.empty[String]
  def doReport(dia: Diagnostic)(using Context): Unit =
    val level = dia match
      case _: Diagnostic.Error   => "error"
      case _: Diagnostic.Warning => "warning"
      case _                     => "info"
    val line = if dia.pos.exists then dia.pos.line + 1 else 0
    val msg = dia.msg
    val text = msg.message.linesIterator.nextOption.getOrElse("").take(140)
    rows += s"$level\t$line\t${msg.errorId}\t${msg.errorId.errorNumber}\t${msg.kind}\t${dia.getClass.getSimpleName}\t$text"

/** Writes dotty's diagnostics on each one-file test of `dir`, compiled with its `//> using options`,
 *  to `outFile`: file, level, line, message id, its number, kind, diagnostic class, first line.
 */
@main def warnOracle(dir: String, outFile: String): Unit =
  val files = Files.list(Paths.get(dir)).iterator.asScala.filter(_.toString.endsWith(".scala")).toList.sortBy(_.toString)
  val out = new java.io.PrintWriter(outFile)
  val classes = Files.createTempDirectory("w110")
  for f <- files do
    val options = Files.readAllLines(f).asScala.toList
      .filter(_.startsWith("//> using option"))
      .flatMap(_.split("\\s+").drop(3).map(_.stripPrefix("\"").stripSuffix("\"").stripSuffix(",")))
    val reporter = Collect()
    val args = Array("-usejavacp", "-d", classes.toString, "-color:never") ++ options ++ Array(f.toString)
    try Driver().process(args, reporter)
    catch case e: Throwable => reporter.rows += s"crash\t0\t\t\t\t\t${e.getClass.getName}"
    for r <- reporter.rows do out.println(s"${f.getFileName}\t$r")
    out.flush()
  out.close()

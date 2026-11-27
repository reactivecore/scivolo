//> using scala 3.9.0
//> using dep org.scala-lang::scala3-compiler:3.9.0
//> using dep org.scala-sbt:compiler-interface:1.11.0

// Compiles the files given after the output file with dotty, with the callback sbt's bridge
// gives it, and writes the dependencies and used names dotty reports to Zinc as scivolo-jvm's
// `--zinc-api` records (crates/jvm/src/report.rs), sorted: a binary dependency's class path
// entry as `jdk`, a jar's file name or `out` for a directory.

import dotty.tools.dotc.Driver
import dotty.tools.dotc.sbt.interfaces.IncrementalCallback
import dotty.tools.dotc.util.SourceFile
import java.nio.file.{Files, Path, Paths}
import scala.jdk.CollectionConverters.*

@main def record(out: String, args: String*): Unit =
  val records = scala.collection.mutable.Set[String]()
  val root = Paths.get("").toAbsolutePath
  def source(s: SourceFile) = root.relativize(Paths.get(s.file.absolutePath)).toString
  def entry(p: Path) =
    val s = p.toString
    if s.startsWith("/modules/") then "jdk" else if s.endsWith(".jar") then p.getFileName.toString else "out"
  val callback = new IncrementalCallback:
    override def enabled = true
    override def usedName(className: String, name: String, scopes: java.util.EnumSet[xsbti.UseScope]) =
      records += s"use\t$className\t$name\t${scopes.asScala.toList.map(_.toString).sorted.mkString("\\n")}"
    override def classDependency(on: String, from: String, context: xsbti.api.DependencyContext) =
      records += s"dep\t$from\t$context\t$on"
    override def binaryDependency(
        entryPath: Path,
        binaryName: String,
        from: String,
        fromSource: SourceFile,
        context: xsbti.api.DependencyContext
    ) = records += s"binary\t${source(fromSource)}\t$from\t$context\t$binaryName\t${entry(entryPath)}"
  val driver = new Driver:
    override protected def initCtx = super.initCtx.fresh.setIncCallback(callback)
  val reporter = driver.process(args.toArray)
  if reporter.hasErrors then sys.exit(1)
  Files.write(Paths.get(out), records.toList.sorted.mkString("", "\n", "\n").getBytes)

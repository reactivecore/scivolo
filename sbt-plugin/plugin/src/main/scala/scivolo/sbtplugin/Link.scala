package scivolo.sbtplugin

import java.util.concurrent.TimeUnit
import sbt.*
import scala.scalanative.build.NativeConfig
import scala.sys.process.Process

/** Links a Scala Native executable with the distribution's scivolo-aot. */
private[sbtplugin] object Link {

  /** The Scala Native version of the runtime libraries scivolo-aot links. */
  val RuntimeVersion = "0.5.13"

  /** Scala Native's runtime libraries that scivolo-aot brings itself, as sbt-scala-native names them. */
  private val RuntimeLibraries =
    Set("nativelib", "clib", "posixlib", "windowslib", "javalib", "auxlib", "scalalib", "scala3lib")

  /** A runtime library jar: its name and version, e.g. `nativelib_native0.5_3-0.5.13.jar`. */
  private val RuntimeJar = """([a-z0-9]+)_native[0-9.]+_[0-9.]+-(.+)\.jar""".r

  /** The suffix of the stamp file beside an executable: a hash of what it was linked from. */
  private val StampSuffix = ".scivolo-link"

  /** scivolo-aot's options naming a classpath entry and the executable. */
  private val ClasspathOption = "--cp"
  private val OutputOption = "-o"

  /** What a link reads: the main class `main` of `classpath` linked by `aot` with `config` into `output`. */
  final case class Input(aot: File, classpath: Seq[File], main: Option[String], config: NativeConfig, output: File)

  /**
   * Determines the command that links `in`: scivolo-aot with the classpath but the runtime
   * libraries it brings itself. Refuses a project without a main class, a runtime library of
   * another Scala Native version and the `nativeConfig` settings `NativeOptions` refuses.
   */
  def command(in: Input): Seq[String] = {
    val main = in.main.getOrElse(throw new MessageOnlyException("No main class to link"))
    val classpath = in.classpath.filter(_.exists).filterNot(isRuntimeLibrary)
    Seq(in.aot.getAbsolutePath) ++
      classpath.flatMap(f => Seq(ClasspathOption, f.getAbsolutePath)) ++
      NativeOptions.of(in.config) ++
      Seq("--main", main, OutputOption, in.output.getAbsolutePath)
  }

  /** Runs `command` and returns its executable. */
  def run(command: Seq[String], log: Logger): File = {
    val output = outputOf(command)
    IO.delete(output)
    IO.createDirectory(output.getParentFile)
    log.debug(command.mkString("Running ", " ", ""))
    val start = System.nanoTime
    val exit = Process(command).!(log)
    if (exit != 0) throw new MessageOnlyException(s"scivolo-aot failed to link $output (exit $exit)")
    log.info(s"scivolo-aot linked $output in ${TimeUnit.NANOSECONDS.toMillis(System.nanoTime - start)} ms")
    output
  }

  /**
   * Runs `command` as `run` does, skipped when the stamp beside the executable says that the
   * classpath, the options and the distribution are those of the last link.
   */
  def runUnlessUnchanged(command: Seq[String], log: Logger): File = {
    val output = outputOf(command)
    val dist = file(command.head).getParentFile.getParentFile
    val stampFile = new File(output.getPath + StampSuffix)
    val stamp = Stamp.of(dist +: valuesOf(command, ClasspathOption).map(file), command)
    if (output.isFile && stampFile.isFile && IO.read(stampFile) == stamp) return output

    IO.delete(stampFile)
    run(command, log)
    IO.write(stampFile, stamp)
    output
  }

  /** Determines the executable sbt-scala-native links in `crossTarget`, `-test` added for tests. */
  def output(crossTarget: File, moduleName: String, config: NativeConfig, test: Boolean): File = {
    val base = if (config.baseName.nonEmpty) config.baseName else moduleName
    crossTarget / (if (test) s"$base-test" else base)
  }

  private def outputOf(command: Seq[String]): File = file(valuesOf(command, OutputOption).last)

  private def valuesOf(command: Seq[String], option: String): Seq[String] =
    command.sliding(2).collect { case Seq(`option`, value) => value }.toSeq

  /**
   * Determines whether `file` is a runtime library scivolo-aot brings itself, refusing one of
   * another Scala Native version.
   */
  private def isRuntimeLibrary(file: File): Boolean = file.getName match {
    case RuntimeJar(name, version) if RuntimeLibraries(name) =>
      val native = version.replace("%2B", "+").split('+').last
      if (native != RuntimeVersion) {
        throw new MessageOnlyException(
          s"${file.getName}: Scivolo links Scala Native $RuntimeVersion, not $native; " +
            s"use sbt-scala-native $RuntimeVersion or disablePlugins(ScivoloPlugin)"
        )
      }
      true
    case _ => false
  }
}

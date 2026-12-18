// No enablePlugins(ScivoloPlugin): Scivolo links the Scala Native project by itself.
enablePlugins(ScalaNativePlugin)

name := "hello"
scalaVersion := "3.9.0"
libraryDependencies += "org.scalameta" % "munit_native0.5_3" % "1.3.6" % Test

lazy val checkLink = inputKey[Unit](
  "Checks that scivolo-aot linked the executable of `main`, `test`, `release-fast` or `release-full`, and whether it did since the last check (`true`) or not (`false`)"
)

lazy val checkOutput = inputKey[Unit]("Checks what the main executable prints")

def executable(dir: File, name: String, kind: String): File =
  dir / (if (kind == "main") name else s"$name-$kind")

checkLink := {
  val Seq(kind, relinked) = Def.spaceDelimited().parsed
  val exe = executable(crossTarget.value, moduleName.value, kind)
  val content = new String(IO.readBytes(exe), "ISO-8859-1")
  assert(content.contains("scivolo_aot_"), s"$exe is not linked by scivolo-aot")
  val last = target.value / s"last-link-$kind"
  val modified = exe.lastModified.toString
  if (last.exists) assert((IO.read(last) != modified) == relinked.toBoolean, s"$exe relinked: ${!relinked.toBoolean}")
  IO.write(last, modified)
}

checkOutput := {
  val expected = Def.spaceDelimited().parsed.mkString(" ")
  val exe = executable(crossTarget.value, moduleName.value, "main")
  val out = scala.sys.process.Process(exe.getAbsolutePath).!!
  assert(out == expected + "\n", s"$exe printed: $out")
}

lazy val checkReleaseMode = inputKey[Unit](
  "Checks `LinktimeInfo.releaseMode` of the executable of `main`, `release-fast` or `release-full`"
)

checkReleaseMode := {
  val Seq(kind, expected) = Def.spaceDelimited().parsed
  val exe = executable(crossTarget.value, moduleName.value, kind).getAbsolutePath
  val out = scala.sys.process.Process(Seq(exe, "mode")).!!
  assert(out == expected + "\n", s"$exe has releaseMode $out")
}

lazy val checkMaxHeap = inputKey[Unit](
  "Checks the maximum heap size of the main executable: `built` bytes, and `env` bytes when GC_MAXIMUM_HEAP_SIZE is `env`"
)

checkMaxHeap := {
  val Seq(built, env) = Def.spaceDelimited().parsed
  val exe = executable(crossTarget.value, moduleName.value, "main").getAbsolutePath
  val withoutEnv = scala.sys.process.Process(Seq(exe, "heap")).!!
  assert(withoutEnv == built + "\n", s"$exe has a maximum heap of $withoutEnv")
  val withEnv = scala.sys.process.Process(Seq(exe, "heap"), None, "GC_MAXIMUM_HEAP_SIZE" -> env).!!
  assert(withEnv == env + "\n", s"$exe has a maximum heap of $withEnv with GC_MAXIMUM_HEAP_SIZE=$env")
}

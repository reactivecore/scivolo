// Derived from Scala Native 0.5.13 (Apache-2.0, see native/LICENSE-scala-native.md); changed:
//   project/VarHandleTestSources.scala
//> using scala 3.9.0
//> using dep org.freemarker:freemarker:2.3.35

// Writes the VarHandle test matrices of Scala Native's unit tests, generated from the FreeMarker
// templates of directory `args(0)`, into directory `args(1)` (Scala 3 with a JDK 9+: static shapes).

import freemarker.template.{Configuration, TemplateExceptionHandler}

import java.io.StringWriter
import java.nio.file.{Files, Paths}

@main def varHandleTests(templates: String, out: String): Unit =
  val configuration = Configuration(Configuration.VERSION_2_3_35)
  configuration.setDirectoryForTemplateLoading(Paths.get(templates).toFile)
  configuration.setDefaultEncoding("UTF-8")
  configuration.setTemplateExceptionHandler(TemplateExceptionHandler.RETHROW_HANDLER)
  configuration.setLogTemplateExceptions(false)
  configuration.setWrapUncheckedExceptions(true)
  configuration.setFallbackOnNullLoopVariable(false)

  val matrices = List("Matrix", "DiscardedMatrix", "WideningMatrix", "BoxingMatrix", "OperandMatrix")
  val shapes = for matrix <- matrices; isStatic <- List(false, true) yield (s"VarHandle${matrix}Test.scala.ftl", isStatic)

  Files.createDirectories(Paths.get(out))
  for (name, isStatic) <- shapes :+ ("VarHandlePrimitiveLookupTest.scala.ftl", false) do
    val output = StringWriter()
    configuration.getTemplate(name).process(java.util.Map.of("isStatic", Boolean.box(isStatic)), output)
    val generated = (if isStatic then name.replace("VarHandle", "VarHandleStatic") else name).stripSuffix(".ftl")
    Files.writeString(Paths.get(out, generated), output.toString)

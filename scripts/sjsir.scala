//> using scala 3.9.0
//> using dep org.scala-js:scalajs-ir_2.13:1.22.0

// Reads Scala.js IR files (.sjsir) through Scala.js's own IR library. `print FILE|DIR...` prints
// each class as `IRTreePrinter` does, the files in path order. `check FILE|DIR...` fails unless
// every file is what Scala.js's serializer writes for the class it holds, with the method hashes
// its hasher computes; it names each file that is not.

import java.io.{ByteArrayOutputStream, StringWriter}
import java.nio.ByteBuffer
import java.nio.file.{Files, Path, Paths}
import scala.jdk.CollectionConverters.*
import org.scalajs.ir.{Hashers, Printers, Serializers, Trees, Version}
import org.scalajs.ir.Trees.{ClassDef, MethodDef}

@main def sjsir(command: String, paths: String*): Unit =
  val files = paths.flatMap(irFiles).sorted
  command match
    case "print" => files.foreach(f => println(s"-- $f\n${show(read(f))}"))
    case "check" =>
      val bad = files.flatMap(f => difference(f).map(f -> _))
      bad.foreach((f, why) => println(s"$why: $f"))
      println(s"${files.size - bad.size} of ${files.size} files as Scala.js writes them")
      if bad.nonEmpty then sys.exit(1)
    case other => sys.error(s"unknown command $other: print or check")

def irFiles(p: String): Seq[Path] =
  val path = Paths.get(p)
  if Files.isDirectory(path) then
    Files.walk(path).iterator.asScala.filter(_.toString.endsWith(".sjsir")).toSeq
  else Seq(path)

def read(f: Path): ClassDef = Serializers.deserialize(ByteBuffer.wrap(Files.readAllBytes(f)))

def show(c: ClassDef): String =
  val out = StringWriter()
  Printers.IRTreePrinter(out).print(c)
  out.toString

def bytes(c: ClassDef): Array[Byte] =
  val out = ByteArrayOutputStream()
  Serializers.serialize(out, c)
  out.toByteArray

/** Why file `f` is not what Scala.js writes for its class, if it is not. */
def difference(f: Path): Option[String] =
  val original = Files.readAllBytes(f)
  val c = read(f)
  if !bytes(c).sameElements(original) then Some("serialized differently")
  else if !bytes(rehashed(c)).sameElements(original) then Some("hashed differently")
  else None

/** Class `c` with the hash of each of its hashed methods computed again; unversioned ones stay so. */
def rehashed(c: ClassDef): ClassDef =
  val methods = c.methods.map { m =>
    if !m.version.sameVersion(m.version) then m
    else
      val MethodDef(flags, name, originalName, args, resultType, body) = m
      Hashers.hashMethodDef(
        MethodDef(flags, name, originalName, args, resultType, body)(m.optimizerHints, Version.Unversioned)(using m.pos))
  }
  ClassDef(c.name, c.originalName, c.kind, c.jsClassCaptures, c.superClass, c.interfaces,
    c.jsSuperClass, c.jsNativeLoadSpec, c.fields, methods, c.jsConstructor, c.jsMethodProps,
    c.jsNativeMembers, c.topLevelExportDefs)(c.optimizerHints)(using c.pos)

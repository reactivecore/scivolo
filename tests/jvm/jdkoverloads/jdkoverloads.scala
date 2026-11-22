import java.io.{File, FileOutputStream}
import java.util.jar.{JarFile, JarOutputStream}
import java.util.zip.{ZipEntry, ZipFile}

@main def jdkoverloads =
  val f = File.createTempFile("jdkoverloads", ".jar")
  f.deleteOnExit()
  val out = new JarOutputStream(new FileOutputStream(f))
  out.putNextEntry(new ZipEntry("a.txt"))
  out.write(1)
  out.closeEntry()
  out.close()
  val jar = new JarFile(f, true, ZipFile.OPEN_READ, Runtime.Version.parse("17"))
  println(jar.isMultiRelease)
  println(jar.size)
  jar.close()

package scivolo.programs

import java.io.File
import java.lang.reflect.InvocationTargetException
import java.net.URLClassLoader

/** Runs the `main` of each class its arguments name through `Runner`, one after another, an
  * argument `name=dir` loading the class from the class directory `dir` in a class loader of its
  * own.
  */
object JvmRunner:
  def main(args: Array[String]): Unit =
    for arg <- args do Runner.run(arg, () => run(arg))

  def run(arg: String): Unit =
    val (name, loader) = arg.split("=", 2) match
      case Array(name, dir) => (name, URLClassLoader(Array(File(dir).toURI.toURL), getClass.getClassLoader))
      case _ => (arg, getClass.getClassLoader)
    Thread.currentThread.setContextClassLoader(loader)
    val main = Class.forName(name, true, loader).getMethod("main", classOf[Array[String]])
    try main.invoke(null, Array.empty[String])
    catch case e: InvocationTargetException if e.getCause != null => throw e.getCause

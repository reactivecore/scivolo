//> using dep org.scala-js:scalajs-junit-test-runtime_2.13:1.23.0
import org.scalajs.junit.{Bootstrapper, TestMetadata}
import scala.concurrent.Future
import scala.scalajs.reflect.Reflect
import scala.util.{Success, Try}

abstract class EmptyBootstrapper extends Bootstrapper {
  def beforeClass(): Unit = ()
  def afterClass(): Unit = ()
  def before(instance: Object): Unit = ()
  def after(instance: Object): Unit = ()
  def tests(): Array[TestMetadata] = Array()
  def invokeTest(instance: Object, name: String): Future[Try[Unit]] = Future.successful(Success(()))
  def newInstance(): Object = new Object
}

object Empty extends EmptyBootstrapper

object Main {
  def main(args: Array[String]): Unit = {
    println(Reflect.lookupLoadableModuleClass("Empty$").map(_.loadModule() == Empty))
    println(Reflect.lookupInstantiatableClass("EmptyBootstrapper").isDefined)
  }
}

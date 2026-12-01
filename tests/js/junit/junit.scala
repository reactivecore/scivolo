//> using dep org.scala-js:scalajs-junit-test-runtime_2.13:1.23.0
package junittests

import org.junit.*
import org.junit.Assert.*
import sbt.testing.*
import scala.concurrent.Future
import scala.util.{Failure, Try}

class PassingTests {
  private var steps = 0

  @Before def setUp(): Unit = steps += 1
  @After def tearDown(): Unit = println(s"after, steps $steps")

  @Test def adds(): Unit = assertEquals(1, steps)
}

object PassingTests {
  @BeforeClass def start(): Unit = println("before class")
  @AfterClass def stop(): Unit = println("after class")
}

class FailingTests {
  @Test def fails(): Unit = assertEquals("wrong sum", 5, 2 + 2)
}

class ThrowingTests {
  @Test def throws(): Unit = throw new IllegalStateException("boom")
}

class ExpectingTests {
  @Test(expected = classOf[IllegalStateException]) def expects(): Unit = throw new IllegalStateException
}

class MissingTests {
  @Test(expected = classOf[IllegalStateException], timeout = 100000L) def misses(): Unit = ()
}

class TimedTests {
  @Test(timeout = 100000L) def quick(): Unit = ()
}

class AsyncTests {
  @Test def later(): Future[Try[Unit]] = Future.successful(Failure(new AssertionError("later")))
}

class IgnoredTests {
  @Ignore @Test def ignored(): Unit = fail("ran")
}

abstract class BaseTests {
  @Test def inherited(): Unit = assertTrue(true)
}

class InheritedTests extends BaseTests

class OverridingTests extends BaseTests {
  override def inherited(): Unit = fail("ran")
  @Test def own(): Unit = ()
}

abstract class OverriddenBase {
  @Test def overridden(): Unit = fail("overridden ran")
  @Test private def hidden(): Unit = fail("hidden ran")
}

class OverloadingTests extends OverriddenBase {
  override def overridden(): Unit = ()
  def kept(n: Int): Unit = ()
  @Test def kept(): Unit = ()
}

object Suites {
  class NestedTests {
    @Test def nested(): Unit = assertEquals(3, 1 + 2)
  }

  object Deeper {
    class DeepTests {
      @Test def deep(): Unit = fail("deep")
    }
  }

  def make(): Any = {
    class LocalTests {
      @Test def local(): Unit = ()
    }
    new LocalTests
  }
}

class Holder {
  def make(): Any = {
    class LocalTests {
      @Test def inClass(): Unit = ()
    }
    new LocalTests
  }
}

class NoTests {
  def helper(): Int = 1
}

trait MixinTests {
  @Test def fromTrait(): Unit = assertEquals(2, 1 + 1)
}

class MixedTests extends MixinTests

class NamedTests {
  @Test def `3€`(): Unit = ()
}

object Operators extends Enumeration {
  val / = Value
}

/** Runs the test classes with the Scala.js JUnit framework, one after the other, and prints the
 *  events it reports. */
object Runner {
  private val handler = new EventHandler {
    def handle(e: Event): Unit = {
      val error = if (e.throwable().isDefined()) s": ${e.throwable().get().getMessage()}" else ""
      println(s"${e.fullyQualifiedName()} ${e.selector()} ${e.status()}$error")
    }
  }

  private val logger = new Logger {
    def ansiCodesSupported(): Boolean = false
    def error(msg: String): Unit = ()
    def warn(msg: String): Unit = ()
    def info(msg: String): Unit = ()
    def debug(msg: String): Unit = ()
    def trace(t: Throwable): Unit = ()
  }

  def main(args: Array[String]): Unit = {
    val framework = new com.novocode.junit.JUnitFramework
    val fingerprint = framework.fingerprints()(0)
    val runner = framework.runner(Array("-n"), Array(), null)
    val classes = List("PassingTests", "FailingTests", "ThrowingTests", "ExpectingTests", "MissingTests", "TimedTests", "AsyncTests",
      "IgnoredTests", "InheritedTests", "OverridingTests", "OverloadingTests", "Suites$NestedTests",
      "Suites$Deeper$DeepTests", "MixedTests", "NamedTests",
      "Suites$LocalTests$1", "Holder$LocalTests$2")
    println(Operators./)
    val defs = classes.map(c => new TaskDef(s"junittests.$c", fingerprint, false, Array(new SuiteSelector)))
    run(runner.tasks(defs.toArray).toList)
  }

  private def run(tasks: List[Task]): Unit = tasks match {
    case task :: rest => task.execute(handler, Array(logger), _ => run(rest))
    case Nil => println("done")
  }
}

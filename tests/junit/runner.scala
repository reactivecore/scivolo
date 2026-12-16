//> using scala 3.9.0

// Runs JUnit test classes: in the VM every one it finds on its classpath (`runner`), in an executable
// those named (`classes`). The VM provides the list of `…$scalanative$junit$bootstrapper` modules
// through two externs; an executable finds them by reflective instantiation.

import scala.scalanative.junit.Bootstrapper
import scala.scalanative.reflect.Reflect
import scala.scalanative.runtime.{Intrinsics, toRawPtr}
import scala.scalanative.unsafe.*
import scala.util.{Failure, Success, Try}

@extern object scivolo:
  def scivolo_bootstrapper_count(): CInt = extern
  def scivolo_bootstrapper(i: CInt): CVoidPtr = extern
  def scivolo_bootstrapper_name(i: CInt): CString = extern

def isAssumption(t: Throwable): Boolean =
  t.isInstanceOf[org.junit.AssumptionViolatedException] ||
    t.isInstanceOf[org.junit.internal.AssumptionViolatedException]

// Like `Try`, but also catches fatal throwables such as `LinkageError`, as JUnit does.
def capture[A](body: => A): Try[A] =
  try Success(body)
  catch { case t: Throwable => Failure(t) }

def attempt(body: => Any): Try[Unit] = capture(body).map(_ => ())

def runTest(b: Bootstrapper, name: String, expected: Class[?]): Try[Unit] =
  val wantException = expected != classOf[org.junit.Test.None]
  capture(b.newInstance()).flatMap { instance =>
    val result = attempt(b.before(instance)).flatMap { _ =>
      capture(b.invokeTest(instance, name)).flatMap(_.value.get.flatten)
    }
    val checked = (result, wantException) match
      case (Success(_), true)                            => Failure(new AssertionError(s"Expected exception: ${expected.getName}"))
      case (Failure(t), true) if expected.isInstance(t) => Success(())
      case (other, _)                                    => other
    checked.flatMap(_ => attempt(b.after(instance)))
  }

// Runs the test classes `bootstrappers` (class name, bootstrapper), each class's tests in its
// order or, with `byName`, sorted by name; prints a line per test and the counts, and ends the
// process.
def runAll(bootstrappers: Seq[(String, Bootstrapper)], byName: Boolean = false): Unit =
  var (passed, failed, skipped) = (0, 0, 0)
  for (cls, b) <- bootstrappers if !b.testClassMetadata().ignored do
    attempt(b.beforeClass()) match
      case Failure(t) if isAssumption(t) =>
        skipped += b.tests().length
        println(s"SKIP $cls: $t")
      case Failure(t) =>
        failed += 1
        println(s"FAIL $cls beforeClass: $t")
      case Success(_) =>
        for t <- (if byName then b.tests().sortBy(_.name) else b.tests()) do
          if t.ignored then skipped += 1
          else
            runTest(b, t.name, t.annotation.expected) match
              case Success(_) =>
                passed += 1
                println(s"PASS $cls.${t.name}")
              case Failure(e) if isAssumption(e) =>
                skipped += 1
                println(s"SKIP $cls.${t.name}")
              case Failure(e) =>
                failed += 1
                println(s"FAIL $cls.${t.name}: $e")
        attempt(b.afterClass())
  println(s"passed $passed, failed $failed, skipped $skipped")
  System.exit(0)

// Runs the test classes whose names contain one of the plain arguments (all if there are
// none), except those containing an argument given as `-part`.
@main def runner(filter: String*): Unit =
  val (excluded, included) = filter.partition(_.startsWith("-"))
  def selected(cls: String) =
    (included.isEmpty || included.exists(cls.contains)) && !excluded.exists(e => cls.contains(e.drop(1)))
  runAll(for
    i <- 0 until scivolo.scivolo_bootstrapper_count()
    cls = fromCString(scivolo.scivolo_bootstrapper_name(i))
    if selected(cls)
  yield cls -> Intrinsics.castRawPtrToObject(toRawPtr(scivolo.scivolo_bootstrapper(i))).asInstanceOf[Bootstrapper])

// Runs the test classes named in full by the arguments, in an executable, their tests by name.
@main def classes(names: String*): Unit =
  val bootstrappers = names.map { cls =>
    val module = Reflect.lookupLoadableModuleClass(cls + "$scalanative$junit$bootstrapper$")
    cls -> module.getOrElse(throw new ClassNotFoundException(cls)).loadModule().asInstanceOf[Bootstrapper]
  }
  runAll(bootstrappers, byName = true)

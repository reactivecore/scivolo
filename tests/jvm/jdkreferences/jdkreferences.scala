import java.nio.file.{Files, Path}
import java.time.LocalDate
import java.time.temporal.{ChronoField, ChronoUnit, Temporal, TemporalAccessor}

class Version(val n: Int) extends Comparable[Version]:
  def compareTo(o: Version): Int = n - o.n

def next(t: Temporal): Temporal = t.plus(1, ChronoUnit.DAYS)
def year(t: TemporalAccessor): Int = t.get(ChronoField.YEAR)
def accept(p: Path): Boolean = false
def newer(v: Version): Int = v.n + 1
def fill(b: java.nio.CharBuffer): Int = -1
def report(t: Thread, e: Throwable): Unit = println(e.getMessage)

def compare(c: Comparable[Version]): Int = c.compareTo(Version(6))
def read(r: Readable): Int = r.read(null)

@main def jdkreferences =
  println(LocalDate.of(2020, 1, 1).`with`(next))
  println(LocalDate.of(2020, 1, 1).query(year))
  val files = Files.newDirectoryStream(Path.of("."), accept)
  println(files.iterator.hasNext)
  files.close()
  println(compare(newer))
  println(read(fill))
  val handler: Thread.UncaughtExceptionHandler = report
  handler.uncaughtException(Thread.currentThread, RuntimeException("reported"))

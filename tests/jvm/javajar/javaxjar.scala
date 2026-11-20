import javax.annotation.Nonnull
import javax.annotation.processing.Processor
import javax.fixture.{Inject, Singleton, Version}

@Singleton
class Service @Inject() (@Nonnull val x: Int)

object JavaxJar {
  def main(args: Array[String]): Unit = {
    println(classOf[Service].getAnnotation(classOf[Singleton]) != null)
    println(classOf[Service].getConstructors()(0).getAnnotation(classOf[Inject]) != null)
    println(Version.name() + " " + Version.NAME)
    println(classOf[Processor].getName)
  }
}

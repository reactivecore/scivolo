import java.lang.management.{ManagementFactory, ThreadInfo}

/** Calls of `ThreadInfo`, a class in the JDK and a trait in Scala Native's javalib. */
object threadinfos {
  def main(args: Array[String]): Unit = {
    val infos: Seq[ThreadInfo] = ManagementFactory.getThreadMXBean.dumpAllThreads(false, false).toSeq
    println(infos.sortBy(_.getThreadName).exists(_.getThreadName == "main"))
    val state: ThreadInfo => Thread.State = _.getThreadState
    println(infos.exists(i => state(i) == Thread.State.RUNNABLE && i.getLockName == null))
  }
}

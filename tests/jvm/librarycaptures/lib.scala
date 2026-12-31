import language.experimental.captureChecking

class Source
class Label[T]
/** A repeated parameter whose capture set names another parameter. */
case class Labels(source: Source^, labels: Label[Int]^{source}*)

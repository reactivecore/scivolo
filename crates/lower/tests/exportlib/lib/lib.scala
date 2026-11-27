package lib

class GenericTag
class TextTag extends GenericTag

trait Tags {
  type Tag <: GenericTag
  protected def make(): Tag
  lazy val script: Tag = make()
}

object Text {
  object all extends Tags {
    type Tag = TextTag
    protected def make(): TextTag = TextTag()
  }
}

export Text.all.script

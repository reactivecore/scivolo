package lib

trait Builder[PR <: Builder[PR]] { self: PR =>
  def name: String
  def me: PR = this
  def described: String = s"builder ${me.name}"
}

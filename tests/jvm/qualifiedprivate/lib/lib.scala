package org.lib.util

trait Buildable[T] { def name: String }

trait LowPriority {
  implicit def public[T]: Buildable[T] = new Buildable[T] { def name = "public" }
}

object Buildable extends LowPriority {
  private[lib] implicit def hidden[T]: Buildable[T] = new Buildable[T] { def name = "hidden" }
}

trait Tied[T] { def name: String }

object Tied {
  private[lib] implicit def hidden[T]: Tied[T] = new Tied[T] { def name = "hidden" }
  implicit def public[T]: Tied[T] = new Tied[T] { def name = "public" }
}

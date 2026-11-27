package pkgaccessorlib

package inner {
  private[pkgaccessorlib] object Hidden {
    inline def one: Int = 1
  }
}

package api {
  trait Api {
    inline def one: Int = pkgaccessorlib.inner.Hidden.one
  }

  class Impl extends Api
}

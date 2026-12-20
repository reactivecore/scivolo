package b;

import a.O;

class J extends a.P {
  public O.New fresh() { return new O.New(); }
  public In in() { return new In(); }
  public Out out() { return new Out(); }
}

class In {
  public String toString() { return "b.In"; }
}

class Out {
  public String toString() { return "b.Out"; }
}

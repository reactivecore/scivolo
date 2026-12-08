class A {
    public static class Foo extends B.Foo {
        public String tag() { return "A"; }
    }
}

class B {
    public static class Foo {
        public String tag() { return "B"; }
    }
}

public record Q(int i, A.Foo f) {
    public Q(int i, B.Foo f) {
        this(-1, new A.Foo());
    }
}

package jav;

public class Counter {
    public static class Step {
        public int size() { return 1; }
    }

    private int count;

    public int next() { return ++count; }
}

public record R(int i, String s) {
    public R(int i, java.lang.String s) {
        this.i = i;
        this.s = s.toUpperCase();
    }
}

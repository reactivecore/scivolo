package legacy;

public interface Defaulted {
    default String name() {
        return "defaulted";
    }
}

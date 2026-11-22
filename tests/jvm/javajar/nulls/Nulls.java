package nulls;

import javax.annotation.Nonnull;
import javax.annotation.Nullable;
import org.jetbrains.annotations.NotNull;

public class Nulls {
    @Nullable public static String field = null;

    @Nullable public static String maybe() { return null; }

    @org.jetbrains.annotations.Nullable public static String jetMaybe() { return null; }

    @Nonnull public static String sure(String s) { return "sure " + s; }

    @NotNull public static String jetSure() { return "jet"; }

    public static String plain() { return "plain"; }
}

package javax.fixture;

import javax.annotation.Nonnull;

@Singleton
public final class Version {
    public static final String NAME = "fixture";

    @Inject
    public Version() {}

    public static @Nonnull String name() {
        return NAME;
    }
}

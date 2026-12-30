public class Outer
{
    private sealed class Hidden
    {
    }

    internal sealed class Internal
    {
    private const string Text = "public class Inner { }";
    }

    public enum Mode
    {
        A
    }

    // public class Inner { }
}

internal sealed class Closed
{
    public sealed class Inner
    {
    }
}

public class Host
{
    protected struct Pair
    {
    }

    protected internal class Shared
    {
    }

    public sealed class Builder
    {
    }
}

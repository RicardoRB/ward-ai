public class Outer
{
    private class Hidden
    {
    }

    internal class Internal
    {
    }

    public enum Mode
    {
        A
    }

    // public class Inner { }
    private string text = "public class Inner { }";
}

internal class Closed
{
    public class Inner
    {
    }
}

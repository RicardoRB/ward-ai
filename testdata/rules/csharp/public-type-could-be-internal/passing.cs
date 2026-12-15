using System;
using Xunit;

internal class Hidden
{
}

internal interface IHidden
{
}

public class Serializable
{
    [Obsolete]
    public int Old { get; set; }
}

[Serializable]
public class Marked
{
}

public class Tests
{
    [Fact]
    public void Works()
    {
    }
}

public class Failure : Exception
{
}

internal class Outer
{
    public class Inner
    {
    }

    private class Secret
    {
    }

    protected class Shared
    {
    }
}

using System;
using System.Collections.Generic;

namespace Shop;

internal class Made
{
}

internal class Held
{
}

internal class Registered
{
}

internal class Reflected
{
}

internal class Typed
{
}

internal class Targeted
{
}

internal class Derived : Made
{
}

internal class Notified : IDisposable
{
    public void Dispose()
    {
    }
}

internal class Marked
{
    [Obsolete]
    public void Old()
    {
    }
}

[Serializable]
internal class Tagged
{
}

internal abstract class Template
{
}

internal static class Tools
{
}

internal class Program
{
    private static Targeted field = new();

    private static Targeted Property { get; } = new();

    private static Typed local = new();

    public static void Main()
    {
        var made = new Made();
        var derived = new Derived();
        var held = new List<Held>();
        var type = typeof(Reflected);
        Register<Registered>();
        Typed ready = new();
    }

    private static void Register<T>()
    {
    }
}

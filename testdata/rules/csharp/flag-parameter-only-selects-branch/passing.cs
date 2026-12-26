using System;

public class Passing
{
    // never called with a literal
    public void Dynamic(bool verbose)
    {
        if (verbose) { Console.WriteLine("v"); }
    }

    // the flag is stored
    public bool Stored(bool keep)
    {
        if (keep) { Console.WriteLine("k"); }
        return keep;
    }

    // the flag is passed on
    public void Forward(bool deep)
    {
        if (deep) { Console.WriteLine("d"); }
        Dynamic(deep);
    }

    // the flag is combined into a value, not into a condition
    public bool Combined(int size, bool strict)
    {
        return strict && size > 3;
    }

    // the flag is not read as a branch test
    public int Counted(bool plus)
    {
        var step = plus ? 1 : -1;
        return step + (plus ? 1 : 0) + Convert.ToInt32(plus);
    }

    // private methods are skipped
    private void Hidden(bool quiet)
    {
        if (quiet) { Console.WriteLine("q"); }
    }

    // overrides follow their base method
    public override string ToString()
    {
        return "x";
    }

    // another overload can take the same literal
    public void Print(bool wide) { if (wide) { Console.WriteLine("w"); } }
    public void Print(object value, int copies = 1) { }

    // ref parameters keep the caller's value
    public void Toggle(ref bool state)
    {
        if (state) { Console.WriteLine("t"); }
    }

    // the argument is not a literal
    public void Ask(bool loud)
    {
        if (loud) { Console.WriteLine("l"); }
    }

    // the flag is never read
    public void Ignore(bool unused) { }

    // a loop condition is not a branch
    public void Loop(bool again)
    {
        while (again) { Console.WriteLine("r"); }
    }

    public void Use(bool value)
    {
        Ignore(true);
        Loop(true);
        Extensions.Mark("a", true);
        Dynamic(value);
        Hidden(true);
        Print(true);
        Stored(true);
        Forward(true);
        Combined(1, true);
        Counted(true);
        var flag = false;
        Ask(flag);
        Ask(!flag);
        var state = true;
        Toggle(ref state);
        Console.WriteLine("Dynamic(true)"); // Dynamic(false)
    }
}

public class Fakes
{
    public void Test(bool value)
    {
        if (value) { }
    }
}

public class TestClassHolder
{
    [Xunit.Fact]
    public void Checks(bool value)
    {
        if (value) { }
    }

    public void Use(Fakes fakes)
    {
        Checks(true);
    }
}

public static class Extensions
{
    // extension methods are called on their first parameter
    public static void Mark(this string text, bool loud)
    {
        if (loud) { Console.WriteLine(text); }
    }
}

// support/Callers.cs calls these names, but never on a receiver that is known to be the type
public class Silent
{
    public void Trace(bool all)
    {
        if (all) { Console.WriteLine("t"); }
    }

    public void Flush(bool now)
    {
        if (now) { Console.WriteLine("f"); }
    }
}

public partial class Split
{
    public void Merge(bool hard)
    {
        if (hard) { Console.WriteLine("m"); }
    }
}

public class Twin
{
    public void Sync(bool all)
    {
        if (all) { Console.WriteLine("s"); }
    }
}

namespace Shop.Hidden
{
    public class Vault
    {
        public void Seal(bool hard)
        {
            if (hard) { Console.WriteLine("v"); }
        }
    }
}

// the dispose pattern sets the signature
public class Resource : IDisposable
{
    public void Dispose()
    {
        Dispose(true);
        GC.SuppressFinalize(this);
    }

    protected virtual void Dispose(bool disposing)
    {
        if (disposing) { Console.WriteLine("d"); }
    }
}

public class AsyncResource
{
    protected void DisposeAsync(bool disposing)
    {
        if (disposing) { Console.WriteLine("a"); }
    }

    public void Use()
    {
        DisposeAsync(false);
    }
}

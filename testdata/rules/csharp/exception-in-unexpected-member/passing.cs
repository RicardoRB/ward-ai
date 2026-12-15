using System;
using System.Collections.Generic;

public class Value
{
    public bool Ready => throw new InvalidOperationException("no");

    public int Size
    {
        get { throw new NotSupportedException(); }
    }

    public string Name
    {
        get { throw new ObjectDisposedException("x"); }
    }

    public int this[int index]
    {
        get { throw new ArgumentOutOfRangeException(nameof(index)); }
    }

    public int Lookup
    {
        set { throw new ArgumentException("bad"); }
    }

    public override bool Equals(object other)
    {
        try
        {
            throw new InvalidCastException();
        }
        catch (InvalidCastException)
        {
            return false;
        }
    }

    public override int GetHashCode()
    {
        Action later = () => throw new Exception();
        return 1;
    }

    public override string ToString()
    {
        return "value";
    }

    public void Dispose(bool disposing)
    {
        throw new Exception();
    }

    public void Run()
    {
        throw new Exception();
    }

    public static bool operator <(Value a, Value b) => throw new Exception();

    public static bool operator >(Value a, Value b) => throw new Exception();

    public static explicit operator int(Value a)
    {
        throw new FormatException();
    }

    public int Fail()
    {
        try
        {
            return 1;
        }
        catch (Exception)
        {
            throw;
        }
    }
}

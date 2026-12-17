using System;

public class Value
{
    public bool Ready => throw new Exception("no");

    public int Size
    {
        get { throw new ArgumentException("bad"); }
    }

    public override bool Equals(object other)
    {
        throw new InvalidCastException();
    }

    public override int GetHashCode() => throw new NotImplementedException();

    public override string ToString()
    {
        throw new FormatException();
    }

    public void Dispose()
    {
        throw new ObjectDisposedException("x");
    }

    ~Value()
    {
        throw new Exception();
    }

    static Value()
    {
        throw new Exception();
    }

    public static bool operator ==(Value a, Value b) => throw new InvalidOperationException();

    public static bool operator !=(Value a, Value b) => throw new InvalidOperationException();

    public static implicit operator int(Value a)
    {
        throw new FormatException();
    }
}

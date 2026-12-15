using System;

public interface IReader
{
    int Read(Span<byte> buffer);
}

public class Parser
{
    // The data is changed.
    public void Assign(Span<int> data) => data[0] = 1;

    public void Increment(Span<int> data, int i) => data[i]++;

    public void Compound(Span<int> data) => data[0] += 2;

    public void Prefix(Span<int> data) => ++data[0];

    public void Decrement(Span<int> data) => data[1]--;

    public void PreDecrement(Span<int> data) => --data[1];

    public void Out(Span<int> data) => int.TryParse("1", out data[0]);

    public void Fill(Span<int> data) => data.Fill(0);

    public void Clear(Span<int> data) => data.Clear();

    public void Sort(Span<int> data) => data.Sort();

    public void ByReference(Span<int> data)
    {
        ref int first = ref data[0];
        first = 3;
    }

    public ref int ReturnReference(Span<int> data) => ref data[0];

    public void Handing(Span<int> data) => Other(ref data[0]);

    public void MemberWrite(Span<Point> points) => points[0].X = 1;

    public void EachByReference(Span<int> data)
    {
        foreach (ref var item in data)
        {
            item = 0;
        }
    }

    // The data is handed on, kept or sliced.
    public void Pass(Span<int> data) => Other(data);

    public Span<int> Return(Span<int> data) => data;

    public Span<int> Slice(Span<int> data) => data.Slice(1);

    // Not used at all, or by reference.
    public void Unused(Span<int> data)
    {
    }

    public void Reference(ref Span<int> data) => data = default;

    public int Output(out Span<int> data)
    {
        data = default;
        return 0;
    }

    // Already read-only.
    public int Read(ReadOnlySpan<int> data) => data[0];

    // A signature that cannot change alone.
    public virtual int Overridable(Span<int> data) => data[0];

    public int Delegated(Span<int> data) => data[0];

    private static void Other(Span<int> data)
    {
    }

    private static void Other(ref int value)
    {
    }

    public void Bind() => Callback(Delegated);

    private static void Callback(SpanReader reader)
    {
    }

    private delegate int SpanReader(Span<int> data);
}

public struct Point
{
    public int X;
}

public class Implementation : IReader
{
    public int Read(Span<byte> buffer) => buffer.Length;
}

public class Hidden : IReader
{
    int IReader.Read(Span<byte> buffer) => buffer.Length;
}

public abstract class Base
{
    public abstract int Count(Span<int> data);

    public virtual int Length(Span<int> data) => data.Length;
}

public class Derived : Base
{
    public override int Count(Span<int> data) => data.Length;

    public override int Length(Span<int> data) => data.Length;
}

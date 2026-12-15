using System;

readonly struct Whole
{
    private readonly int x;
    public int Get() { return x; }
}

struct Mutable
{
    private int count;
    public int Number { get; set; }
    public int Compute() { count = 1; return count; }
}

struct Settable
{
    private readonly int x;
    public int Number { get; set; }
    public int Read() { Number = 1; return x; }
}

struct Reassigns
{
    private readonly int x;
    public void Reset() { this = default; }
}

struct Empty
{
}

struct Primary(int seed)
{
    private readonly int x = 1;
}

partial struct Split
{
    private readonly int x;
}

struct Event
{
    private readonly int x;
    public event Action Changed;
}

struct Members
{
    private int count;
    public readonly int Already() { return count; }
    public static int Shared() { return 1; }
    public int Calls() { return Math.Abs(count); }
    public int Lambda() { Func<int> f = () => count; return 0; }
    public int Writes() { count = 1; return count; }
    public int Steps() { return count++; }
    public int Reference() { return Pass(ref count); }
    private static int Pass(ref int value) { return value; }
    public int Auto { get; }
    public int Setter { get { return count; } set { count = value; } }
    public int this[int index] { get { return count; } }
}

using System;

struct Point
{
    private readonly int x;
    private readonly int y;
    public int Sum { get; }
    public int Label { get; init; }
    public static int Count;
    public const int Max = 3;

    public Point(int x, int y)
    {
        this.x = x;
        this.y = y;
        Sum = x + y;
        Label = 0;
    }
}

struct Counter
{
    private int count;

    public int Current => count;
    public int Twice { get { return count * 2; } }
    public int Get() { return count; }
    public int Next() { return ++count; }
    public int Reset { get; set; }
    public override string ToString() { return count.ToString(); }
    public int Doubled() { return count * 2; }
    public void Nothing() { }
}

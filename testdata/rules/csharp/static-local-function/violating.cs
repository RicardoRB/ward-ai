using System;

class Shapes
{
    private int scale = 2;

    public int Area(int width, int height)
    {
        int Multiply(int a, int b)
        {
            return a * b;
        }

        int Twice(int v) => v + v;

        return Multiply(width, height) + Twice(width) * scale;
    }

    public int Parse(string text)
    {
        return Digits(text);

        static int Digits(string s) { return s.Length; }

        int Describe(string label) { return Console.Out.ToString().Length + label.Length; }
    }

    private static int shared = 3;

    public int Shared()
    {
        return Read();

        int Read() { return shared; }
    }
}

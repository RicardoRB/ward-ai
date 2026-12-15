using System;
using System.Collections.Generic;

class Shapes
{
    private int scale = 2;
    private static int shared = 3;
    public int Bonus { get; set; }

    public int Capturing(int width)
    {
        int offset = 4;
        int local = width;

        int ReadsParameter() { return width + 1; }
        int ReadsLocal() { return offset * 2; }
        int ReadsField() { return scale + 1; }
        int ReadsProperty() => Bonus;
        int UsesThis() { return this.scale; }
        int Outer() { return Inner(); }
        int Inner() { return offset; }

        static int AlreadyStatic(int v) { return v; }

        return ReadsParameter() + ReadsLocal() + ReadsField() + ReadsProperty() + UsesThis() + Outer() + AlreadyStatic(local);
    }

    public int Instance()
    {
        return Helper();

        int Helper() { return Twice(2); }
    }

    int Twice(int v) { return v * 2; }

    public int Shadow(int count)
    {
        int Add(int count2) { return count + count2; }
        return Add(1);
    }

}

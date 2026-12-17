using System;
using System.Collections.Generic;

public class Cache
{
    private int size;
    private int total;
    private int viaMethod;
    private int stepped;
    private int lazy;
    private int reference;
    private string label;
    private readonly int fixedSize;
    public int open;
    private static int shared;
    private Point point;
    private int viaOther;
    private int nothing;

    public Cache(int size, Cache other)
    {
        this.size = size;
        total = 0;
        fixedSize = size;
        other.viaOther = 1;
        label = "x";
        Action later = () => { lazy = 1; };
    }

    public void Grow()
    {
        total += 1;
        viaMethod = 2;
        stepped++;
        Take(ref reference);
        label = "y";
    }

    private void Take(ref int value) { }

    public void Show(string text)
    {
        var size = text.Length;
        size = 3;
    }
}

public struct Point
{
    private int x;

    public Point(int x)
    {
        this.x = x;
    }
}

public partial class Split
{
    private int size;

    public Split(int size)
    {
        this.size = size;
    }
}

using System;

public class Source
{
    public event EventHandler<EventArgs> Changed;
    public event EventHandler Plain;
    internal delegate void Hidden(object sender, EventArgs e);
    public delegate int Returns(object sender, EventArgs e);
    public delegate void Other(string sender, EventArgs e);
    public delegate void NotArgs(object sender, string e);
    public delegate void Three(object sender, EventArgs e, int extra);
    public delegate void ByRef(object sender, ref EventArgs e);
    public delegate void Unknown(object sender, MissingArgs e);
    public delegate void Generic<T>(object sender, T e);
}

internal delegate void InternalHandler(object sender, EventArgs e);

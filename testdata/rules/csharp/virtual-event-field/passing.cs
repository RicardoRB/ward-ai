using System;

public class Source
{
    public event EventHandler Changed;

    public virtual event EventHandler Custom
    {
        add { }
        remove { }
    }

    public virtual void Run() { }

    // public virtual event EventHandler Changed;
    private string text = "public virtual event EventHandler Changed;";
}

using System;

public class Source
{
    public virtual event EventHandler Changed;

    protected virtual event EventHandler Closed, Opened;
}

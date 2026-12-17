using System;

public class Source
{
    public delegate void ChangedHandler(object sender, ChangedArgs e);

    public event ChangedHandler Changed;
}

public class ChangedArgs : EventArgs { }

public delegate void PlainHandler(object sender, EventArgs e);

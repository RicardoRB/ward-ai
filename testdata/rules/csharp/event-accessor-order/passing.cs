using System;
public class A
{
    public event EventHandler E { add { } remove { } }
    public event EventHandler F;
    // public event EventHandler G { remove { } add { } }
    private string text = "{ remove { } add { } }";
}

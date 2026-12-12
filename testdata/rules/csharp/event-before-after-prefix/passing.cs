using System;

public class Window
{
    public event EventHandler Closing;

    public event EventHandler Opened;

    public event EventHandler Beforehand;

    // public event EventHandler BeforeClose;
    private string text = "public event EventHandler BeforeClose;";
}

using System;
using System.Diagnostics;

public class Info
{
    public void Show()
    {
        var a = Environment.ProcessId;
        var b = Environment.ProcessPath;
        var c = Environment.CurrentManagedThreadId;
        var d = Process.GetCurrentProcess().ProcessName;
    }

    // var a = Process.GetCurrentProcess().Id;
    private string text = "var a = Process.GetCurrentProcess().Id;";
}

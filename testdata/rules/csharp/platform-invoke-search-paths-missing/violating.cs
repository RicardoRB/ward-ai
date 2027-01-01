using System;
using System.Runtime.InteropServices;

public class Native
{
    [DllImport("The3rdAssembly.dll")]
    public static extern int MessageBox(IntPtr hWnd, string text, string caption, uint type);
}

public class Lookalikes
{
    [DllImport("myuser32.dll")] // stays
    public static extern int First();

    [DllImport("x.dll", EntryPoint = "user32.dll")] // stays
    public static extern int Second();
}

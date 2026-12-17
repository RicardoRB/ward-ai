using System;
using System.Runtime.InteropServices;

public class Native
{
    [DllImport("The3rdAssembly.dll")]
    public static extern int MessageBox(IntPtr hWnd, string text, string caption, uint type);
}

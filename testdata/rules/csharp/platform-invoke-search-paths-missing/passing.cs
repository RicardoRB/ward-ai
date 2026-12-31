using System;
using System.Runtime.InteropServices;

public class Native
{
    [DllImport("The3rdAssembly.dll")]
    [DefaultDllImportSearchPaths(DllImportSearchPath.SafeDirectories)]
    public static extern int MessageBox(IntPtr hWnd, uint type);

    public int Plain() => 1;

    // [DllImport("x.dll")] public static extern int F();
    private string text = "[DllImport(\"x.dll\")] public static extern int F();";
}

public class Windows
{
    [DllImport("user32.dll")]
    public static extern int First();

    [System.Runtime.InteropServices.DllImport("x.dll"), DefaultDllImportSearchPaths(DllImportSearchPath.System32)]
    public static extern int Second();

    [DllImportAttribute("USER32", CharSet = CharSet.Unicode)]
    public static extern int Third();
}

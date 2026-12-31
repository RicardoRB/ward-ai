using System.Runtime.InteropServices;

public class Native
{
    [DllImport("x.dll")]
    [DefaultDllImportSearchPaths(DllImportSearchPath.SafeDirectories)]
    public static extern int First();

    [DllImport("y.dll")]
    [DefaultDllImportSearchPaths(DllImportSearchPath.System32 | DllImportSearchPath.UserDirectories)]
    public static extern int Second();

    // [DefaultDllImportSearchPaths(DllImportSearchPath.AssemblyDirectory)]
    private string text = "[DefaultDllImportSearchPaths(DllImportSearchPath.AssemblyDirectory)]";
}

public class Windows
{
    [DllImport("User32.dll")]
    [DefaultDllImportSearchPaths(DllImportSearchPath.AssemblyDirectory)]
    public static extern int First();
}

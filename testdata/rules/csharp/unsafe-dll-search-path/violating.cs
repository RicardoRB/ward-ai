using System.Runtime.InteropServices;

public class Native
{
    [DllImport("x.dll")]
    [DefaultDllImportSearchPaths(DllImportSearchPath.AssemblyDirectory)]
    public static extern int First();

    [DllImport("y.dll")]
    [DefaultDllImportSearchPaths(DllImportSearchPath.System32 | DllImportSearchPath.ApplicationDirectory)]
    public static extern int Second();
}

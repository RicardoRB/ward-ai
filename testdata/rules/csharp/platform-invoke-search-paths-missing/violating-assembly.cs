using System.Runtime.InteropServices;

[assembly: DefaultDllImportSearchPaths(DllImportSearchPath.System32)]

public class Native
{
    [DllImport("The3rdAssembly.dll")]
    public static extern int Beep();
}

using System.Runtime.InteropServices;

public class Native
{
    [DllImport("lib")]
    public static extern int Open(string path);

    [DllImport("lib", SetLastError = true)]
    public static extern int Close(int handle, string name);
}

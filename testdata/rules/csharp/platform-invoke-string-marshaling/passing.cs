using System.Runtime.InteropServices;

public class Native
{
    [DllImport("lib", CharSet = CharSet.Unicode)]
    public static extern int Open(string path);

    [DllImport("lib")]
    public static extern int Close([MarshalAs(UnmanagedType.LPWStr)] string name);

    [DllImport("lib")]
    public static extern int Count(int handle);

    public int Plain(string text) => 1;

    // [DllImport("lib")] public static extern int Open(string path);
    private string text = "[DllImport(\"lib\")] public static extern int Open(string path);";
}

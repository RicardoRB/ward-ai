using System.Runtime.InteropServices;
using System.Text;

public static class Native
{
    [DllImport("kernel32.dll")]
    private static extern int GetName(char[] buffer, int size);

    [DllImport("lib")]
    public static extern void Fill(int id, string text);

    // not an import: an ordinary method may take a builder
    public static void Append(StringBuilder text, int count) { }

    // an extern method without DllImport is not a native import of this kind
    public static extern void Other(StringBuilder text);
}

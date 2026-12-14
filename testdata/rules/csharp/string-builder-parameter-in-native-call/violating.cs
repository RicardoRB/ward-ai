using System.Runtime.InteropServices;
using System.Text;

public static class Native
{
    [DllImport("kernel32.dll")]
    private static extern int GetName(StringBuilder buffer, int size);

    [DllImport("lib")]
    public static extern void Fill(int id, System.Text.StringBuilder text);
}

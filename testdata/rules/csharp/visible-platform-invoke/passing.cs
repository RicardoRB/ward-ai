using System.Runtime.InteropServices;

public class Native
{
    [DllImport("kernel32")]
    private static extern int GetTick();

    [DllImport("user32")]
    internal static extern int Beep(int a);

    public int Tick() => GetTick();

    [Obsolete]
    public int Plain() => 1;

    // [DllImport("kernel32")] public static extern int GetTick();
    private string text = "[DllImport(\"kernel32\")] public static extern int GetTick();";
}

internal class Hidden
{
    [DllImport("kernel32")]
    public static extern int GetTick();
}

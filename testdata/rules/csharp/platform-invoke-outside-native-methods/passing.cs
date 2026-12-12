using System.Runtime.InteropServices;

internal static class NativeMethods
{
    [DllImport("user32")]
    internal static extern int Beep(int a);
}

internal static class SafeNativeMethods
{
    [DllImport("user32")]
    internal static extern int Tick();
}

public class Window
{
    public int Run() => 1;

    // [DllImport("user32")] private static extern int Beep(int a);
    private string text = "[DllImport(\"user32\")] private static extern int Beep(int a);";
}

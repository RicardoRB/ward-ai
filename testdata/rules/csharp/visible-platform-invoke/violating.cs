using System.Runtime.InteropServices;

public class Native
{
    [DllImport("kernel32")]
    public static extern int GetTick();

    [DllImport("user32")]
    protected static extern int Beep(int a);
}

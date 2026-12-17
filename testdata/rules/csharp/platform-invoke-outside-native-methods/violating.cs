using System.Runtime.InteropServices;

public class Window
{
    [DllImport("user32")]
    private static extern int Beep(int a);
}

using System.Diagnostics;
using System.Threading;

public class Info
{
    public void Show()
    {
        var a = Process.GetCurrentProcess().Id;
        var b = Process.GetCurrentProcess().MainModule.FileName;
        var c = Thread.CurrentThread.ManagedThreadId;
    }
}

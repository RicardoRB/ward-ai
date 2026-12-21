public class Widget : pb::IMessage
{
    pbr::MessageDescriptor pb::IMessage.Descriptor { get { return null; } }

    public void Run()
    {
    }
}

public class Helpers
{
    private static string _q(string v) => v;

    public async Task Can_do_ígnored()
    {
    }

    public void Éxito()
    {
    }
}

public static class Native
{
    [DllImport("libc")]
    private static extern uint getuid();

    [DllImport("libc", EntryPoint = "getpid")]
    internal static extern int getpid();

    public static extern void sync();
}

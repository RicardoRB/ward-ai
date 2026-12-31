using System.Text;

public class Sample
{
    public void Run()
    {
#if NET7_0_OR_GREATER
        var a = Encoding.UTF8.GetBytes("hello");
#else
        var a = Encoding.UTF8.GetBytes("hello");
#endif
        var a = Encoding.UTF8.GetBytes("hello");
    }
}

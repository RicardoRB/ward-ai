using System.Text;

public class Sample
{
    public void Run()
    {
#if NET7_0_OR_GREATER
        System.Console.WriteLine();
#else
        var a = Encoding.UTF8.GetBytes("hello");
#endif
    }
}

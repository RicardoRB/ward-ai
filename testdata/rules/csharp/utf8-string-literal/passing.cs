using System.Text;

public class Bytes
{
    public byte[] Get(string text)
    {
        var a = Encoding.UTF8.GetBytes(text);
        var b = Encoding.ASCII.GetBytes("hello");
        var c = "hello"u8.ToArray();
        return a;
    }

    // Encoding.UTF8.GetBytes("hello");
    private string note = "Encoding.UTF8.GetBytes(\"hello\")";
}

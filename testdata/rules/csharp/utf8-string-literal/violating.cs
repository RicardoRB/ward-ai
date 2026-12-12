using System.Text;

public class Bytes
{
    public byte[] Get()
    {
        return Encoding.UTF8.GetBytes("hello");
    }
}

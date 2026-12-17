public class Buffers
{
    public byte[] Empty() => new byte[0];

    public string[] None()
    {
        return new string[] { };
    }

    public int[] Implicit()
    {
        return new int[] { };
    }
}

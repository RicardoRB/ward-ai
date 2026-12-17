public class Box
{
    public int Size { get; set; }

    public Box Inner;

    public void Run(Box other)
    {
        this.Size = this.Size;
        other.Size = other.Size;
        Inner.Size = Inner.Size;
    }
}

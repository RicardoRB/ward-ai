public class Box
{
    public int Size { get; set; }

    public void Run(Box other)
    {
        this.Size = other.Size;
        other.Size = this.Size;
        this.Size += this.Size;
        Size = Size + 1;
    }

    // this.Size = this.Size;
    private string text = "this.Size = this.Size;";
}

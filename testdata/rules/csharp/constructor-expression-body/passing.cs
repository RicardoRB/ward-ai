public class Box
{
    private int size;
    private int other;

    public Box(int size) => this.size = size;

    public Box()
    {
        size = 1;
        other = 2;
    }

    public Box(string text)
    {
    }

    public void Run()
    {
        Init();
    }

    private void Init() { }

    // public Box(int size) { this.size = size; }
    private string text = "public Box(int size) { this.size = size; }";
}

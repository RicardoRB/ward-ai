public class Box
{
    private int size;

    public Box(int size)
    {
        this.size = size;
    }

    public Box() : this(1)
    {
        Init();
    }

    private void Init() { }
}

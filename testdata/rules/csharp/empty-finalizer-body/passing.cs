public class Holder
{
    private int handle;

    ~Holder()
    {
        handle = 0;
    }

    // ~Holder() { }
    private string text = "~Holder() { }";
}

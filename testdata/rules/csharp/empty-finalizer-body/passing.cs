public class Holder
{
    private const string Text = "~Holder() { }";
    private int handle;

    ~Holder()
    {
        handle = 0;
    }

    // ~Holder() { }
}

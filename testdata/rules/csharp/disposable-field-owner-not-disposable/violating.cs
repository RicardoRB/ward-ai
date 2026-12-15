using System.IO;

public class Logger
{
    private readonly FileStream stream = new FileStream("a.log", FileMode.Create);
}

public class Fetcher
{
    private MemoryStream client;

    public Fetcher()
    {
        this.client = new MemoryStream();
    }
}

public class Reader
{
    private StreamReader reader = new StreamReader("b.txt");
}

using System;
using System.IO;
using System.Threading.Tasks;

public class Reports
{
    private StreamReader kept;

    public string Using(string path)
    {
        using var reader = new StreamReader(path);
        return reader.ReadToEnd();
    }

    public string UsingStatement(string path)
    {
        using (var reader = new StreamReader(path))
        {
            return reader.ReadToEnd();
        }
    }

    public string Straight(string path)
    {
        var reader = new StreamReader(path);
        var text = reader.ReadToEnd();
        reader.Dispose();
        return text;
    }

    public string InFinally(string path, bool skip)
    {
        var reader = new StreamReader(path);
        try
        {
            if (skip)
            {
                return null;
            }
            return reader.ReadToEnd();
        }
        finally
        {
            reader.Dispose();
        }
    }

    public string Conditional(string path)
    {
        var reader = new StreamReader(path);
        var text = reader.ReadToEnd();
        reader?.Dispose();
        return text;
    }

    public StreamReader Returned(string path)
    {
        var reader = new StreamReader(path);
        return reader;
    }

    public void PassedOn(string path)
    {
        var reader = new StreamReader(path);
        Consume(reader);
    }

    public void Stored(string path)
    {
        var reader = new StreamReader(path);
        kept = reader;
    }

    public Func<string> Captured(string path)
    {
        var reader = new StreamReader(path);
        return () => reader.ReadToEnd();
    }

    public void Reassigned(string path)
    {
        var reader = new StreamReader(path);
        reader = new StreamReader(path + "2");
        reader.Dispose();
    }

    public string MethodGroup(string path)
    {
        var reader = new StreamReader(path);
        Action release = reader.Dispose;
        release();
        return null;
    }

    public string NothingToRelease()
    {
        var text = new StringReader("abc");
        var memory = new MemoryStream();
        new MemoryStream();
        return text.ReadToEnd();
    }

    public void NotDisposable()
    {
        var builder = new System.Text.StringBuilder();
        builder.Append("x");
    }

    public void ExitInsideLambda(string path)
    {
        var reader = new StreamReader(path);
        Action stop = () => { return; };
        stop();
        reader.Dispose();
    }

    private static void Consume(StreamReader reader)
    {
        reader.Dispose();
    }
}

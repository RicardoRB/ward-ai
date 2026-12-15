using System;
using System.IO;

public class Reports
{
    public void NeverDisposed(string path)
    {
        var reader = new StreamReader(path);
        var text = reader.ReadToEnd();
    }

    public string SkippedByReturn(string path, bool skip)
    {
        var reader = new StreamReader(path);
        if (skip)
        {
            return null;
        }
        var text = reader.ReadToEnd();
        reader.Dispose();
        return text;
    }

    public void SkippedByThrow(string path, int count)
    {
        StreamReader reader = new StreamReader(path);
        if (count < 0) throw new ArgumentException("count");
        reader.Close();
    }

    public void Dropped(string path)
    {
        new StreamReader(path);
    }
}

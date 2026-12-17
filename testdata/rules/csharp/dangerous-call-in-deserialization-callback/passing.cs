using System;
using System.IO;
using System.Reflection;
using System.Runtime.Serialization;

[Serializable]
public class Job : IDeserializationCallback, IDisposable
{
    public string Location;

    [OnDeserialized]
    private void Restored(StreamingContext context)
    {
        var exists = File.Exists(Location);
        Action later = () => File.Delete(Location);
    }

    public void OnDeserialization(object sender)
    {
        var text = File.ReadAllText(Location);
    }

    public void Dispose()
    {
        File.Delete(Location);
    }

    public void Clean()
    {
        File.Delete(Location);
        Assembly.LoadFrom(Location);
    }
}

public class Plain
{
    public string Location;

    [OnDeserialized]
    private void Restored(StreamingContext context)
    {
        Helper.Delete(Location);
        Mystery.Delete(Location);
    }

    public void OnDeserialization(object sender)
    {
        File.Delete(Location);
    }
}

public static class Helper
{
    public static void Delete(string path) { }
}

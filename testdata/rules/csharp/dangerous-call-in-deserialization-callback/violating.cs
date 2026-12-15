using System;
using System.IO;
using System.Reflection;
using System.Runtime.Serialization;

[Serializable]
public class Job : IDeserializationCallback
{
    public string Location;

    [OnDeserialized]
    private void Restored(StreamingContext context)
    {
        File.Delete(Location);
    }

    [OnDeserializing]
    private void Restoring(StreamingContext context)
    {
        Assembly.LoadFrom(Location);
        new FileInfo(Location).Delete();
    }

    public void OnDeserialization(object sender)
    {
        File.WriteAllText(Location, "done");
        Directory.Delete(Location);
    }
}

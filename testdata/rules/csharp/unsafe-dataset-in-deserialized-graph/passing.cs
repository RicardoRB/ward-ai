using System;
using System.Data;
using System.IO;
using System.Runtime.Serialization.Formatters.Binary;
using System.Web.Services;
using System.Xml.Serialization;

[Serializable]
public class Plain
{
    public string Name { get; set; }
    public Leaf Next { get; set; }
}

[Serializable]
public class Leaf
{
    public int Count;
}

[Serializable]
public class Skipping
{
    [NonSerialized]
    private DataSet cache;
    public string Name;
}

public class Reader
{
    public Plain Read(Stream stream)
    {
        BinaryFormatter formatter = new BinaryFormatter();
        return (Plain)formatter.Deserialize(stream);
    }

    public Skipping ReadSkipping(Stream stream)
    {
        var formatter = new BinaryFormatter();
        return (Skipping)formatter.Deserialize(stream);
    }

    public object Xml(Stream stream)
    {
        var serializer = new XmlSerializer(typeof(Plain));
        return serializer.Deserialize(stream);
    }

    public object Elsewhere(Stream stream)
    {
        var serializer = new XmlSerializer(typeof(ModelFromAnotherFile));
        return serializer.Deserialize(stream);
    }

    public int Count(Stream stream, object holder)
    {
        var formatter = new BinaryFormatter();
        var parsed = (int)formatter.Deserialize(stream);
        return parsed;
    }
}

public class Service
{
    [WebMethod]
    public string Send(string text, Plain value)
    {
        return text;
    }

    public void Plainly(DataTable table)
    {
    }
}

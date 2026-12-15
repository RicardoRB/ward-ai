using System;
using System.Data;
using System.IO;
using System.Runtime.Serialization;
using System.Runtime.Serialization.Formatters.Binary;
using System.ServiceModel;
using System.Web.Services;
using System.Xml.Serialization;

[Serializable]
public class Outer
{
    public Inner Part { get; set; }
}

[Serializable]
public class Inner
{
    private DataSet table;
}

[Serializable]
public class Listing
{
    public System.Collections.Generic.List<Row> Rows;
}

[Serializable]
public class Row : DataTable
{
}

public class Reader
{
    public Outer Read(Stream stream)
    {
        BinaryFormatter formatter = new BinaryFormatter();
        return (Outer)formatter.Deserialize(stream);
    }

    public DataSet ReadSet(Stream stream)
    {
        var formatter = new BinaryFormatter();
        return (DataSet)formatter.Deserialize(stream);
    }

    public object Xml(Stream stream)
    {
        var serializer = new XmlSerializer(typeof(Outer));
        return serializer.Deserialize(stream);
    }

    public object Contract(Stream stream)
    {
        var serializer = new DataContractSerializer(typeof(Listing));
        return serializer.ReadObject(stream);
    }
}

public class Service
{
    [WebMethod]
    public string Send(DataTable table)
    {
        return null;
    }

    [OperationContract]
    public void Store(Outer value)
    {
    }
}

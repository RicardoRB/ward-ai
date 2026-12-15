using System;
using System.Data;
using System.Runtime.Serialization;
using System.Xml.Serialization;

[Serializable]
public class Order
{
    [NonSerialized]
    private DataSet lines;
    private static DataTable shared;
    private string name;
    public DataTable Computed => Build();
    private DataTable Build() { return null; }
}

[DataContract]
public class Invoice
{
    public DataSet NotAMember;
    [DataMember]
    public string Number;
}

[XmlRoot("report")]
public class Report
{
    [XmlIgnore]
    public DataTable Rows { get; set; }
    private DataSet hidden;
}

public class Loose
{
    public DataSet Data;
}

[Serializable]
public class Unknown
{
    private Missing.Table table;
    private DataTable[] many;
}

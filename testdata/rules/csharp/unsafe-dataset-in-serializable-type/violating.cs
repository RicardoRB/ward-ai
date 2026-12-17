using System;
using System.Data;
using System.Runtime.Serialization;
using System.Xml.Serialization;

[Serializable]
public class Order
{
    private DataSet lines;
    public DataTable Totals { get; set; }
}

[DataContract]
public class Invoice
{
    [DataMember]
    public DataSet Items;
}

[XmlRoot("report")]
public class Report
{
    public DataTable Rows { get; set; }
}

[Serializable]
public struct Snapshot
{
    private DataTable table;
}

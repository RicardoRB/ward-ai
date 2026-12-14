using System.Xml;
using System.Xml.Schema;

public class SchemaLoader
{
    public void Load(string address)
    {
        var schemas = new XmlSchemaSet();
        schemas.Add("urn:orders", "https://schemas.example.test/orders.xsd");
        schemas.Add(null, address);
        new XmlSchemaSet().Add("urn:items", address);
    }
}

using System.Xml;
using System.Xml.Schema;

public class SchemaLoader
{
    public void Load(XmlReader reader, XmlSchema parsed, XmlSchemaSet other)
    {
        var schemas = new XmlSchemaSet();
        schemas.Add("urn:orders", reader);
        schemas.Add(parsed);
        schemas.Add(other);
    }
}

public class Registry
{
    public void Add(string name, string value) { }

    public void Fill(Registry registry)
    {
        registry.Add("urn:orders", "orders.xsd");
    }
}

public class Unresolved
{
    public void Load(Mystery schemas)
    {
        schemas.Add("urn:orders", "orders.xsd");
    }
}

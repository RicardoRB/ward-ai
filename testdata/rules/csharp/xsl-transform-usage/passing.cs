using System.Xml.Xsl;

public class Transforms
{
    public void Run()
    {
        var xslt = new XslCompiledTransform();
        xslt.Load("favorite.xsl");
    }

    // XslTransform xslt = new XslTransform();
    private string text = "XslTransform xslt = new XslTransform();";
}

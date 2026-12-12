using System.Xml.Xsl;

public class Transforms
{
    public void Run()
    {
        XslTransform xslt = new XslTransform();
        xslt.Load("favorite.xsl");
    }
}

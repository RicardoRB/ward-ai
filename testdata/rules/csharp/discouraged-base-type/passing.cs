using System;
using System.Xml;

public class Failure : Exception { }

public class Wrapper
{
    private XmlDocument document = new XmlDocument();
}

internal class Hidden : ApplicationException { }

public class Plain { }

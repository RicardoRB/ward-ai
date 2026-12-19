using System;
using System.Xml;

public class Failure : Exception { }

public class Wrapper
{
    private readonly XmlDocument document = new XmlDocument();

    public XmlDocument Document() => document;
}

internal class Hidden : ApplicationException { }

public class Plain { }

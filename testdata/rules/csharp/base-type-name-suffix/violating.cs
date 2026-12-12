using System;
using System.IO;

public class Marker : Attribute
{
}

public class Broken : Exception
{
}

public class Changed : EventArgs
{
}

public class Source : Stream
{
}

using System;
using System.IO;

public class MarkerAttribute : Attribute
{
}

public class BrokenException : Exception
{
}

public class ChangedEventArgs : EventArgs
{
}

public class SourceStream : Stream
{
}

public class Plain
{
}

// public class Marker : Attribute { }
public class Holder
{
    private string text = "public class Marker : Attribute { }";
}

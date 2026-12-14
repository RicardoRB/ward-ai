using System;
using System.IO;

public class ReportException : Exception { }

public class DeepException : ReportException { }

public class LabelAttribute : Attribute { }

public class BufferStream : Stream
{
    public override bool CanRead => true;
}

internal class HiddenException { }

public class Exception2 { }

public class Impl { }

public enum Mode { A }

public enum Modes { A }

public class Flagship { }

public class Unknown : SomethingElse { }

public class UnknownException : SomethingElse { }

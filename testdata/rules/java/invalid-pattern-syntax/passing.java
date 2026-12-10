class Passing {
  Object a = Pattern.compile("(a)");
  boolean b = Pattern.matches("[a-z]", "x");
  Object posix = Pattern.compile("[\\p{Lower}\\p{Upper}\\p{ASCII}\\p{Alpha}\\p{Digit}\\p{Alnum}\\p{Punct}]");
  Object posixMore = Pattern.compile("[\\p{Graph}\\p{Print}\\p{Blank}\\p{Cntrl}\\p{XDigit}\\p{Space}]+");
  Object identifier = Pattern.compile("[\\p{Alpha}_][\\p{Alnum}_]*");
  Object cjk = Pattern.compile("[\\p{IsHan}\\p{InCJK_Unified_Ideographs}\\p{InCJK_Compatibility_Ideographs}]");
  Object single = Pattern.compile("\\p{Alnum}+\\P{XDigit}");
}

class Literals {
  Object a = Pattern.compile("${name}", Pattern.LITERAL);
  Object b = Pattern.compile("\\", Pattern.LITERAL | Pattern.CASE_INSENSITIVE);
  Object c = Pattern.compile("a{1,2}b{3}c{4,}[{]\\{\\p{Alpha}\\Q{\\E");
}

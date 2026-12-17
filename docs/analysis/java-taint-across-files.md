# Java taint across files (#639)

The Java taint rules set `project-flows = true`. The project phase of the analysis
(`project_summaries` in `taint/file.rs`) then does four more things for each rule.

- **Static fields.** A write `Holder.f = value` of a class name stores the field under the project
  class of that simple name, or under the simple name when no file declares the class. A read of
  `Holder.f` in another class is a source with the assumption "the field is written by another
  method", so the flow is `possible` and hidden by the default `min-confidence = proven`.
- **Getters.** A method that returns a field some method stores a tainted value in is re-summarized
  with that field tainted, so its callers get a source (also `possible`).
- **`this.other.f` is not `f`.** The own-field source uses the exact qualifier `=this`; a read of
  `this.other.f` keeps the qualifier `this.other` and no longer matches the field `f` of the class.
- **Callers (`taint/callers.rs`).** A worklist records, for each method parameter, the tainted
  value some call passes it (source, calling method, assumptions) and re-runs the callee with that
  parameter as a source until nothing new is found.

## Both files are reported

A value from file A that reaches a method of file B whose body hits a declared sink gives two
findings: A's at the call (as before) and B's at the sink. B's finding keeps B's own path, its first
step reads `source: <source> (passed by <Owner.method>)`, and its confidence comes from the caller
entry joined with the finding's own assumptions. The sink file is reported only at a declared sink
of the specification, never at a call to another method that is a derived sink: for A -> Mid ->
Shell, Mid is silent and Shell reports the real sink. A line that already has a finding in the file
is not reported again, so a (file, line, rule) is never reported twice.

Reporting both is deliberate: the call is where a fix of the caller (validate, constant) applies,
the sink is where the code that runs the command lives, and a review that opens only one file sees
the problem.

## Cache key

The cache key of the sink file reads what its callers pass: `FileSurface::write_reads` hashes, for
the methods the file declares, the entry of the callers table (source, calling method, assumptions;
no spans, so a line shift in a caller changes nothing), the names of the tainted fields the file
reads and the getters it calls. `Related::read_key` mixes this digest in. Editing only a caller
file therefore re-analyzes the sink file only when what the caller passes changes.
`java_sink_file_findings_follow_the_edits_of_its_callers` in `crates/ward-cli/tests/incremental_cache.rs`
checks warm against cold after each edit.

## Limits

- Serialization between files (an object written to a stream in one class and read in another) is
  not followed: it is neither a call, a field nor a static, and following it needs tracking of the
  object graph.
- The project phase treats every method as external, so a flow that only passes through a helper of
  the same class, an interface dispatch rewrite or a per-file local context is not in the callers
  table; those cases are missed, never invented.
- Class names are recognised by a leading capital letter, and two classes with one simple name in
  different packages share their static fields.
- Instance fields read through a typed variable (`bean.f`), fully qualified `pkg.Holder.f` and
  static imports are not followed.

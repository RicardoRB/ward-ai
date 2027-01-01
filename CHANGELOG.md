# Changelog

All notable changes to Ward are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and Ward uses
[Semantic Versioning](https://semver.org/spec/v2.0.0.html). Ward is in beta, so minor versions may
still change behavior. Breaking changes are called out under **Changed**.

## [0.14.1] - Unreleased

### Added

- Ward can be installed and updated with Homebrew (`brew install ward-ai-hq/tap/ward`) and Scoop, and each release has
  `.deb` and `.rpm` packages for Linux on x86_64 and ARM64 (#1405).
- With `--verbose`, each debug event line says how many milliseconds after the start of the run it was written, and a
  line says how long a slow lowering of a file for its rules took (#1406).

### Changed

- Fourteen Java rules no longer report code their documentation allows or that is not the mistake they name, such as
  `ZoneId.of("UT")`, `Objects.equals` on `double`, a reachability fence in `finally` and a `catch` that calls `fail()`.
  `ward:java/j-unit-use-expected` now proposes `assertThrows` (#1415).
- `duplicate-code` in TypeScript and JavaScript counts the text that a test tool writes into an inline snapshot as one token (#1414).
- `duplicate-code` in Kotlin counts an `actual` function or property that only calls or reads one thing as one token (#1414).
- `ward:swift/redundant-public-accessibility` no longer reports the targets of a library product, or a declaration that
  stays public for another: one its interface writes, a witness, an override or what inlinable code uses (#1414).
- `ward:kotlin/forbidden-method-call` reports a `println` in an extension of a library type that Ward cannot read, with
  low certainty. Such a finding needs a Java installation (#1414).
- Several C# style, naming, ordering and documentation rules no longer report code their StyleCop documentation allows,
  such as names in a `NativeMethods` class, `global using` directives or a partial type in `file-name-first-type`;
  `member-access-order` and `using-static-alphabetical` now also report some members and directives they missed (#1415).
- `no-base-to-string` no longer reports a value a tagged template receives, which nothing turns into text there;
  `String.raw` converts it and is still reported (#1415).
- `no-await-in-loop` no longer reports a read of a stream reader made outside the loop, which takes the chunk
  after the one before (#1415).
- `no-empty-interface` no longer reports an exported interface, which another file may add members to by module
  augmentation; `no-empty-object-type` reports its empty body as before, so a project that selects only
  `no-empty-interface` no longer hears about exported ones (#1415).
- The check of a file with many classes or methods is much faster, with the same findings, for
  `ward:java/use-concurrent-hash-map`, `ward:java/pass-nullable`, `ward:java/assign-field-nullable`,
  `ward:java/unbox-nullable` and `ward:kotlin/class-fan-out-complexity` (#1414).
- A test class with many stubs is checked much faster by `ward:java/mockito-do-setup`, with the same findings (#1414).
- The check of a long Kotlin file with many calls is faster, with the same findings: the declarations that a call can reach
  and the types around a place are looked up, not searched for each call. Long Java files gain from the second too (#1406).
- `ward:kotlin/named-arguments` and `ward:kotlin/unnecessary-braces-around-trailing-lambda` read the parameters of the
  functions and constructors that other files of the project declare, so they report calls into them again, with high
  certainty. Where Ward cannot tell which function a call reaches they stay silent, so they report fewer calls than in
  0.14.0, right ones among them (#1421). A top-level function of another file is read by the package or import that names it. The first run after
  the update reads the Kotlin declarations of the project again (#1414).
- Three Java rules report less: `ward:java/use-concurrent-hash-map` only where the code shows that threads share the
  map, `ward:java/interruption` no longer the future of a static factory of another type, and
  `ward:java/thread-local-usage` no longer a field that its methods fill for each instance (#1414).
- `ward:java/log-forging` reports nothing for a logged object that is proven to write only its class name and hash: a
  class of the project where neither it, a superclass nor a subclass declares `toString()` or carries an annotation that
  may generate one. A field, a getter, a concatenation or an object Ward cannot prove is reported as before (#1414).
- The Rust rules that advise an API or a syntax of a later release report nothing in a package whose `rust-version` is
  older than that release; a package that states no `rust-version` is reported as before. A `rust-version` that cannot
  be read now counts as not stated for the hints of inline format arguments and `as_chunks` too (#1415).
- Fewer false positives in 32 Rust rules, which now leave out the exceptions their documentation lists (#1415).
- `ward:csharp/utf8-string-literal`, `file-scoped-namespace`, `index-from-end`, `zero-length-array-allocation`,
  `out-of-range-guard-throw-helper` and `enum-generic-overload` read the target frameworks and the C# version of the
  project of each file. They report with high certainty only where every target that compiles the line has the form,
  also inside an `#if` for newer targets, and nothing where Ward cannot tell; they no longer report with low certainty,
  so a gate that passed can fail on them. Ward also reads the `Directory.Build.props` and `Directory.Build.targets`
  nearest above each project, not only the one at the root (#1411).
  `file-scoped-namespace` reports only the single namespace that holds every member of its file, and
  `enum-generic-overload` reports `GetName` and `IsDefined` only for a member of the enum, a cast to it or a variable
  the file declares with it, and no type parameter. `out-of-range-guard-throw-helper` reports only a numeric value,
  `index-from-end` only a type known to take `^` or an unknown one read with `Length`, and neither `index-from-end`
  nor `utf8-string-literal` reports inside an expression tree. Projects are found at any depth; linked sources, plain properties and a default written for an
  empty property are read. `static-anonymous-function`, `primary-constructor-preferred` and `unbound-generic-in-nameof`
  read the C# version the same way (#1411).
- A check after an edit no longer lists the whole analysis cache at its end: it does so when the last listing is ten
  minutes old or when it wrote more than 16 MiB itself, so until then the entries can pass `max-size-mib` by what those
  checks wrote. A full check prunes to the limit as before, and the findings are the same (#1406).
- `ward:rust/branches-sharing-code` is in the `strict` preset. It judges a whole `if` / `else if` chain at once, and no
  longer reports a statement that names what an `if let` binds, or one that runs while a branch holds a guard (#1375).
- A check after an edit of a Rust project that uses attributes of libraries or of its own macro crates is much faster,
  with the same findings: the attributes that Ward cannot expand are told to its analyzer once, in place of being found
  unresolved one at a time (#1406).
- The injection rules of Rust, and the others that follow data, check a file with many functions much faster, with the
  same findings (#1414).
- The check of a very long Swift file is much faster, with the same findings: the time of some rules grew with the square
  of the file's length (#1406).
- The check of a very long C# file is faster, with the same findings: the time of `ward:csharp/identifier-underscore` and
  `ward:csharp/span-instead-of-readonly-span` grew with the square of the file's length (#1406).
- A class with many members is checked much faster by rules that look at the shape of what encloses a node, above all
  `ward:csharp/magic-number`, with the same findings: each enclosing node is searched once, not once per finding
  candidate (#1406).
- `ward doctor` and the update notice show the update command of the package manager that installed Ward; other
  installations still get the install script (#1405).
- The update check keeps finding the latest release after the Ward repository moves to another GitHub owner (#1404).
- Swift files parse more than four times as fast, and a run keeps no syntax tree of the whole project in memory, so
  every run of a Swift project is faster and takes less memory (#1361).
- A warm run of a Swift project reads what each unchanged file declares from the cache, and an edit analyses only the
  edited file and the files that use a type whose declaration changed (#1361).
- `ward check --verbose` names the files that a warm run analysed again (`event=files-analysed-again`) (#1361).
- The full check of a Swift project after an edit parses only the edited file for the Swift project rules and holds no
  syntax tree of the others, so it is faster and takes less memory, and so does a first run (#1361).
- In every language, the duplicate code check reads what it needs of each unchanged file from the cache and parses only
  the edited files. The cache takes more disk space for it (#1361).
- A run after an edit parses only the edited C# files for `ward:csharp/flag-parameter-only-selects-branch`, so it is
  faster, and a first run of a C# project takes less memory, because it no longer keeps the type facts of every file
  (#1362).
- A run after an edit of a TypeScript, JavaScript or Vue file analyses again only the files that read what the edit
  changed. A comment, an indentation or a function body that no other file reads no longer analyses every file that
  depends on the edited one (#1399).
- A first run of a TypeScript or JavaScript project takes less memory, because it no longer keeps the syntax tree of
  every file (#1395).
- In a project of Swift or Rust and JavaScript, a comment in a file that others use analyses only that file (#1399).
- A source file over the work limit of 1,000,000 syntax nodes adds little memory to a run: Ward counts it in pieces and
  stops reading it once the limit is passed. A file that passes the limit before its first syntax error is now reported
  as `too-complex`, not as a syntax error (#1299).
- A check no longer waits for the memory of the run to be freed before it reports and ends, so a check of a large
  project ends sooner (#1406).
- A check after an edit of a Rust file that is new or changed starts to load what it knows of the project's types
  sooner and works out right after what the rules ask about that file, so it ends sooner, with the same findings. Such a
  check uses somewhat more memory at its peak (#1406).
- By default the check after an edit (the `edit` profile) analyses only the edited files, also without a `paths`
  table. Duplicate code, project checks, unused definitions, import cycles and architecture rules wait for the full
  check; the summary and the JSON field `projectRulesNotRun` count them. An edit of a configuration file runs the
  whole check, and an edit of a file that no rule reads passes (#1406).
- `ward:java/law-of-demeter`, still in no preset, now measures how far a value is: it reports a method call or a field
  read on a value more than `limit` (new option, default 2) getters or fields of other objects of the project away,
  once, where the chain first goes over the limit. It leaves test code out (#1375).
- The Git hooks run the `ward` check in full, with the project rules; with a `paths` table they report the findings
  of the changed files (#1406).
- A run reads a stored entry of each unchanged file in place of parsing it; the entries count toward the cache's size
  limit. Adding or removing a file no longer analyses the files of other languages again, and a language without files
  is no longer indexed (#1406).
- A run of a Python project reads from the cache what each unchanged file declares for the others (exception classes,
  enum classes, functions that never return, imports). An edit parses only the edited file for it, and a first run
  parses each file once in place of twice (#1406).
- A run of a C# project reads from the cache what each unchanged file declares (types, their members, global
  usings), and an edit parses only the edited file for it (#1406, #1362).
- A run of a TypeScript project reads from the cache which functions of each unchanged file never return. An edit parses
  only the edited file for it, a first run parses on all its threads, and no file is parsed a second time with the
  JavaScript parser for it (#1406).
- Seven Python rules, among them `ward:python/no-self-use`, `ward:python/method-hidden` and
  `ward:python/simplify-boolean-expression`, take less CPU on long files, with the same findings (#1406).
- Python rules that placed each finding by counting from the start of the file, and `ward:python/redefined-while-unused`,
  no longer take four times as long on a file twice as long, and the three rules about variables read before they are
  assigned share one pass. The findings are the same (#1406).
- `ward:rust/borrow-interior-mutable-const` and `ward:rust/manual-noop-waker` search a file once in place of once for
  each match, and `ward:rust/nonsensical-open-options` no longer slows down on a long chain of calls, so both the first
  run and the run after an edit of a Rust project are faster, with the same findings (#1406).
- The taint rules that read the same files share one pass over the whole project, so a run with several of them takes
  less processor time (#1406).
- The check after an edit of a long Rust file takes less processor time: the edited file is parsed once, and the checks
  that match shapes of the syntax tree copy and visit less of it. Preparing the flow of a Swift function with many
  local names, or of a Rust file with many functions and `use` names, no longer copies those names again and again
  (#1406).
- A check after an edit takes what each taint rule found about the project's methods from the last full check and
  analyses only the methods that the edit can change, with the same findings (#1406).
- After an edit, each taint rule reads only the methods that can hold one of its sources, not every method of the
  project, so the check is faster in a large project, with the same findings (#1406).
- To know the types of a Java or Kotlin project, a run after an edit parses only the edited files, and the files that
  name a class the edit added or removed; it reads the classes of the others from the cache. A project with both
  languages reads each file once for the two, and a run takes less memory (#1406).
- The project rules of TypeScript and JavaScript, such as unused exports and unlisted dependencies, share one stored
  summary of each file. A run after an edit parses only the edited files for them, and no run holds the syntax trees of
  the whole project (#1395).
- An edit inside a Rust method no longer analyses every Rust file again, only the edited file and the files that read
  what the edit changes (#1406).
- A check after editing a Rust file takes less CPU and time: the rules that ask for the compiler's facts of one file
  at the same moment now work them out once (#1406).
- A check after editing a long Rust file takes less CPU for the compiler's facts: each fact is placed by a line index
  of the file in place of counting from its start (#1406).
- The Rust rules about a parameter passed by value or by `&mut` search the project for the uses of a function only
  when its body allows a finding, so a check after an edit takes less CPU, with the same findings (#1406).
- Those rules read the calls of a function from the syntax and ask the compiler facts only about its mentions that
  are not calls, so a check after an edit no longer reads the bodies of every caller, with the same findings (#1406).
- The compiler facts of a Cargo workspace keep each package apart unless one holds a file of another, so a check
  after an edit reads only the crates of the edited package and those they depend on, with the same findings (#1406).
- With two or more jobs, a run that analyses an edited Rust file starts to load the compiler facts beside the
  preparation of the files in place of after it, so it is faster, with the same findings (#1406).
- After an edit of a Rust file, the two kinds of compiler facts of the file are worked out at the same time, with the
  same findings (#1406).
- After an edit of a Rust file, its compiler facts are worked out from the moment the file is parsed, beside the rest
  of its preparation, with the same findings (#1406).
- A check after an edit reads only the files of the languages that the edited files can read, so in a project of
  several languages it is faster, with the same findings (#1406).
- A first run takes less memory and less time on very long TypeScript, JavaScript and Vue files: the type facts of a file
  are worked out once and dropped after the last rule that reads them, and a function with thousands of assignments to
  one variable no longer takes memory with the square of its length (#1395).
- Every run takes less memory: Ward no longer holds the compiled rules of languages that the project has no file of,
  and the flow of the unchanged files that a check follows data into takes less room, so the check after an edit of a
  large project gains too (#1395).
- A TypeScript or JavaScript file that uses a class or interface with many members in many places no longer takes memory
  with the square of its length, with the same findings: a class of 1,200 methods goes from about 5 to 0.3 GB (#1395).
- The compiler facts of a Rust project cover its tests, benches and examples too, so the typed Rust rules report there as
  in the rest of the code. Before, only libraries and binaries were loaded and those files gave no such findings. An
  edit below `src` still loads none of them (#1359).
- The Rust compiler facts release what they keep between questions, so a first run of a large Rust project takes less
  memory, for a few percent more processor time. A check after an edit does not release anything (#1359).

### Fixed

- `ecb-mode` (Java and Kotlin) no longer reports `RSA/ECB/OAEP`, the Rust `weak-tls-protocol` no longer reports a
  version that is only matched or compared, and the Kotlin missing KDoc rules skip the body of an enum entry
  (#1415).
- The Java `ecb-mode` also reports a call that names a provider, such as `Cipher.getInstance("AES/ECB/PKCS5Padding",
  "BC")` (#1415).
- A C# file with an empty interpolated string (`$""`) is analysed; it was reported as a syntax error and no rule read it.
- The Python rules for unused code no longer report a name that only a `.pyx`, `.pxd` or `.pxi` file of the project reads,
  calls or imports (#1417).
- The Swift rules follow the exceptions that the documentation of the language and of Apple's frameworks lists (#1415),
  so code written in one of those ways is no longer reported. The injection rules are unchanged.
- `ward:swift/unsafe-public-function` leaves out unchecked memory that only a C callback uses (#1415).
- The check of a long Swift file is faster under `variable-declaration-usage-distance` and `typesafe-array-init`
  (#1415).
- Ward reads Swift that it reported as a syntax error: an attribute after a modifier (`public @objc func`), `#warning`
  in a type body, `case (let f as () -> T)?`, `<let n: Int>`, `init` accessors, `;` after an enum or protocol member and a
  byte order mark (#1415).
- `ward:csharp/missing-frame-protection` no longer reports a web application whose every page is a view of a
  controller that carries an `ActionFilterAttribute` of the project whose `OnResultExecuting` writes
  `X-Frame-Options` or `frame-ancestors` for each view (#1415). Any other page, a controller without the attribute
  or any other form of the filter keeps the finding.
- C# rules no longer report places where the reported form is not a fault (#1415):
  - `ward:csharp/dispose-without-base-call`: a method of the class that the override calls calls `base.Dispose`.
  - `weak-cipher` and `weak-tls-protocol`: the mode or protocol is only compared, tested as a flag or removed.
  - `action-missing-antiforgery`: the project adds an antiforgery filter to the filters of the whole application,
    outside any condition.
  - `unsafe-dll-search-path` and `platform-invoke-search-paths-missing`: imports from `user32.dll`.
  - `sql-built-from-parameter`: the text is made of string literals and constants of the file, and the file gives no
    `CommandText` anything else.
  - `exception-standard-constructors-missing`: the three constructors exist with another access level.
  - `visible-nested-type`: `protected` types and nested classes named `Builder`.
  - `property-name-matches-get-method`: the `Get` method is `[Obsolete]`.
  - `unsealed-public-attribute`: another class of the project derives from the attribute.
  - `array-property`: properties of attribute classes.
  - `single-character-string-argument` and `case-conversion-before-comparison`: lambdas and queries that are
    translated, on an `IQueryable` or `DbSet`, or declared as `Expression<...>`.
  - `constant-array-argument`: static initializers and static constructors, which run once.
- `ward:rust/insecure-random` leaves out a generated character that only names a file which the same function creates
  with `create_new`; the path may also be returned with that file and named in the error of that call, and any other
  use of the name or the path is still reported (#1414).
- 26 Rust rules leave out matches that the source shows to be wrong, or where a fact they need is unknown and the
  guess was mostly wrong, such as `ward:rust/unused-async`, `ward:rust/get-unwrap` and `ward:rust/unused-self` (#1414).
- Three Java and three Kotlin rules decide from the types and declarations that Ward knows and report nothing when it
  knows none (#1412): `ward:java/useless-overriding-method` reports only an override with the inherited signature, not
  one that widens the access or half of an `equals` and `hashCode` pair. `ward:java/unnecessary-static-import` no longer
  reports a constant that is named like a class. `ward:java/optional-map-to-optional` reports only `Optional.map`.
  `ward:kotlin/named-arguments` no longer counts the elements of a `vararg`. `ward:kotlin/forbidden-method-call` no
  longer reports a member with the name of a forbidden top-level function.
  `ward:kotlin/unnecessary-braces-around-trailing-lambda` reports only a lambda that is the last parameter. Some findings
  that were low certainty are now high, so a gate that passed can fail on them. The first run after the update reads the
  Java and Kotlin types of the project again.
- C#, Python and Swift rules that guessed when a type was unknown now report only what the code or the type facts show,
  with high certainty: `settable-collection-property`, `single-character-string-argument`, `redundant-lambda`,
  `check-and-remove-from-set`, `manual-list-copy`, `attribute-defined-outside-init` and `redundant-nil-coalescing`. An
  attribute that a set-up method of a test defines is no longer reported, and a Python class whose base the file does
  not declare is not judged. Some findings that were low certainty are now high, so a gate that passed can fail on
  them (#1412).
- Six TypeScript and JavaScript rules decide from the types that Ward knows, or from what the file declares, and report
  nothing when it knows none (#1412): `no-unsafe-argument`, `require-array-sort-compare`,
  `use-unknown-in-catch-callback-variable`, `new-cap`, `no-unnecessary-type-assertion` and `missing-switch-default`. The
  types behind the `no-unsafe-*` rules follow more of what the compiler does, among them guards, later assignments,
  optional chains, generic overloads and `strictBindCallApply`. A project that sets neither that option nor `strict`
  loses the findings that rest on it. Some findings that were low certainty are now high, so a gate that passed can fail
  on them. The first run after the update reads the TypeScript types of the project again.
- Rules that reported code written that way on purpose now read the code that shows it (#1413). `no-await-in-loop` leaves
  a loop that waits between its steps alone. `ward:java/use-concurrent-hash-map` follows the writes of the map,
  `ward:java/interruption` leaves a `CompletableFuture` alone, and `ward:java/thread-local-usage` a field that could not
  be static. `ward:python/manual-list-copy`, `manual-list-comprehension` and `manual-dict-comprehension` report only
  where a comprehension gives the same result, and the unused rules of Python count a name in a string as a use.
  `ward:csharp/missing-frame-protection` reports only a project that may serve a page. Some findings that were low
  certainty are now high, so a gate that passed can fail on them.
- The Python rules now follow the exceptions that the language and the common style guides document (#1415), so code
  written in one of those ways is no longer reported. For example, `ward:python/function-call-in-default-argument`
  reports a call that gives another value on another run or machine, and no longer one that always gives the same.
- The TypeScript, JavaScript and React rules follow the exceptions that the documentation of the language, of React and
  of the test tools lists (#1415), so code written in one of those ways is no longer reported. For example,
  `no-await-in-loop` accepts the subtests of `node:test`, which run one after another by design.
- The Java and Kotlin rules follow the exceptions that the documentation of the language, of the JDK and of the common
  libraries lists (#1415), so code written in one of those ways is no longer reported. A Kotlin value that a check
  compares with a literal counts as safe only while nothing assigns it again, so no injection finding is lost.
- `ward format` keeps the space of a Rust operator that follows a comment, such as `&& !b`, which it wrote as `&&!b`, and
  no longer puts one into `&a` after an attribute. Code that an earlier version formatted that way is reported by
  `ward format --check` once.
- `ward:python/timeout-error-alias` reports an alias only when the project's minimum Python version already makes it the
  built-in class (#1411).
- The C# rules with a lowest language version (`ward:csharp/static-anonymous-function`,
  `primary-constructor-preferred` and `unbound-generic-in-nameof`) read it as the rules above do:
  they report nothing where a property or a condition decides the version, and a
  `Directory.Build.props` above the project counts (#1411).
- A Rust function whose body holds thousands of integer literals without a type suffix, most often a test that macros
  expand, no longer keeps a check busy for minutes: a first run on a package with one of them went from eight minutes to
  a few seconds. Over a fixed limit, 2,000 such literals under operators or fewer with many closures, Ward leaves
  that function without types. The rules that need them report nothing in it, the rest of the file keeps its types, and
  what the function names counts as used, so an unused item that shares a name with something in it is not reported.
  `--verbose` names each one when the run is not served from the cache (`event=rust_facts_body_left_out`) (#1406).
- The Rust rules that read types or uses, among them `ward:rust/dead-code`, `ward:rust/unused-imports` and
  `ward:rust/needless-pass-by-value`, no longer miss findings in a file with Windows line ends (`\r\n`). Ward looked its
  types and uses up at the wrong places there. Such files can get new findings with high certainty (#1406).
- `ward:rust/log-forging` no longer reports a value that a log macro writes only with `{:?}` or with tracing's `?`,
  which escape its line breaks, nor the headers of a request, which cannot hold one. An error, a report and a type
  with a hand-written `Debug` are still reported (#1375).
- `ward:rust/literal-string-with-formatting-args` reports a string only when every name in its braces is a local or
  parameter in scope, so a route or a template that the code fills itself is no longer reported (#1375).
- `ward:rust/iter-with-drain`, `ward:rust/missing-asserts-for-indexing` and `ward:rust/uninlined-format-args` read the
  types of the compiler, are certain and stay silent where a type is unknown. The first reports only an owned local
  `Vec`, `VecDeque` or `BinaryHeap` that nothing uses after the loop; the second only a slice, a `Vec` or a boxed slice
  whose length the function never looks at; the third only a macro of the standard library, in a package whose
  `rust-version` and edition have inline arguments (#1375).
- `ward:rust/dead-code` and `ward:rust/unused-imports` tell tests from the code that ships: an item or import of a
  library or binary that only tests use is reported, and an item of a test is alive when any test uses it. A name counts
  as used in code that a `cfg` leaves out, such as a Cargo feature or another platform, and where a macro that Ward does
  not expand can read it (#1359).
- `ward:rust/unused-peekable` reports an iterator that is given to a function or adapter that takes any iterator, and
  stays silent for a trait or macro whose use of the iterator it cannot see (#1359).
- `ward:rust/inefficient-to-string` no longer reports `to_string` on a `&&str` (#1359).
- `ward:rust/explicit-auto-deref` no longer reports `&*value` given to a method whose trait decides its parameter by a
  type argument or `Self`, as `From::from` and `PartialEq::eq` do: without the `*` the call would not compile or would
  reach another implementation. `ward:rust/unnecessary-fallible-conversions` no longer reports `try_from` or `try_into`
  when the conversion has an error of its own (#1359).
- `ward:rust/needless-pass-by-value` no longer reports a parameter that an `async move` block takes, nor one of an
  `async fn` or of a function returning `impl Trait` when some call does not await the result on the spot: a reference
  would not live long enough there (#1359).
- `ward:rust/redundant-clone` no longer reports a clone of a value that a closure, such as the one of a lazy iterator,
  still borrows (#1359).
- A check could lose findings in silence when the system could start no thread; the calling thread now does that work.
- An edit inside a Rust function that returns `impl Trait` no longer leaves the findings of other files that read the
  hidden type, such as whether it is `Send`, as they were before the edit (#1406).
- The Rust injection rules no longer take a `Query` or another generic type of an extractor's name for request data
  when it has two or more type arguments, or when the file takes it from a crate that is no web framework, such as the
  `Query` of an entity component system (#1406).
- An edit inside a Rust function that only changes what a name means there, such as another local `use`, a binding
  that shadows it or another path in front of it, or that adds its use as a capture of a format string, no longer
  leaves the findings of the file that declares or imports the name as they were before the edit (#1406).
- `knip-enum-members` treats an enum that a package publishes as public, also through `export { a } from`, and reads
  the importers of a module that passes an enum or namespace on, so `knip-namespace-members` does too. An entry file
  that `package.json` names in the build folder now leads to its source through `outDir` and `rootDir` of the
  tsconfig, for every rule that reads entry files (#1375).
- The unused dependency rules count the commands of the `lint-staged` key, and a command that a source file starts
  with `child_process`, `execa` or `cross-spawn` as they count a command of a script (#1375).
- `ward:typescript/no-extend-native` and `ward:javascript/no-extend-native` no longer report a write of a saved
  original back to its native prototype (#1375).
- `ward:typescript/use-expect` and `ward:javascript/use-expect` count `expect` and `assert` members such as `t.assert`,
  names imported from `node:assert` and calls of a function of the file that asserts; in TypeScript also
  `@ts-expect-error` and `satisfies` (#1375).
- `ward:typescript/use-tailwind-shorthand-classes` and `ward:javascript/use-tailwind-shorthand-classes` report only
  where `package.json` declares Tailwind 3.4 or later, and never `w-screen h-screen`. Like other rules that read
  `package.json`, they now run in the full check, not in the check after an edit (#1375).
- `ward:typescript/no-common-js` is silent in a file that TypeScript takes as CommonJS under `verbatimModuleSyntax`,
  and for a `require` that the file declares, as with `createRequire` (#1375).
- `ward:csharp/null-guard-throw-helper` reports only when every target framework is `net6.0` or later, and now with
  high certainty. A project whose target is not read gets no findings, and neither does a guard
  on a value whose project type, or base class, declares `operator ==` (#1375).
- `ward:csharp/primary-constructor-preferred` reports only from C# 12 and only for a public constructor, not when the
  constructor sets a static member or a property with its own accessor (#1375).
- `ward:csharp/unbound-generic-in-nameof` reports only from C# 14 (#1375).
- C# rules that need a version stay silent where the project writes it under a `Condition` or `Choose`, or computes
  it with `$(...)`, in the `.csproj` or in the root `Directory.Build.props`. A condition that only adds targets to
  `TargetFrameworks` is read: the rules then ask every target of both (#1375).
- `ward:swift/async-without-await` no longer reports a function that the project uses as a value, such as one passed by
  name to another function, a requirement of a Swift Package Manager plugin, or a function of an enum that a protocol
  requires (#1375).
- `ward:swift/unused-setter-value` no longer reports an empty setter that a `{ get set }` requirement of a protocol of
  the project asks for. It reads the whole project, so it now runs in the full check and not after each edit (#1375).
- `ward:swift/unhandled-throwing-task` no longer reports a `Task` that a `map`, `compactMap` or `flatMap` closure
  returns (#1375).
- `ward:java/np-nonnull-param-violation`, `ward:java/null-argument-for-non-null-parameter` and
  `ward:java/pass-nullable` no longer read the parameters of the wrong overload: when a method of the same name has a
  parameter or result type that does not resolve, such as a class of a library that is not on the classpath, or an
  argument of unknown type fits overloads that are annotated differently, nothing is reported for the parameters
  (#1375).
- `ward:kotlin/ignored-return-value` reports a dropped result of a method with `@CheckReturnValue` or `@CheckResult`
  declared in Kotlin, in the same file or another one. Java rules also see the annotations of Kotlin classes and
  methods; a function deprecated at the `HIDDEN` level is no call target (#1375).
- `ward:java/pass-nullable` reports a `null` passed to a parameter of a `@NullMarked` method or constructor that
  another source file declares. A `@Nullable` parameter and a type variable with a `@Nullable` bound take a `null`,
  `@NullMarked` and `@NullUnmarked` on a method are read, and a member class takes the marker of the class around it.
  The nullness rules read `StringUtil.isBlank` and `StringUtil.isEmpty` as null checks (#1375).
- `ward:java/np-method-parameter-tightens-annotation` reads the annotations of the parameter itself, not those of a type
  argument such as `List<@Nullable String>` (#1375).
- The Swift and Rust injection rules follow data into other files also when no rule of another language is
  selected, and also through a free function of another file, called by a path or an imported name in Rust and
  by its name in Swift (#1406).
- The Swift and Rust taint rules no longer take a call of a method or function that the project declares for a
  library's call of the same name, such as an `Interpreter::query(path)` of your own reported as SQL injection; what
  its body does is still reported. Rust also follows a value into a method that takes `self` (#1406).
- A Swift or Rust finding is no longer lost because the value passes through a call on a value of unknown type,
  such as `Bundle.module.url(..)` or `std::env::temp_dir().join(..)`, whose name a method of the project also has
  (#1406).
- A long Rust file with many calls of standard macros such as `println!` or `assert_eq!` is read much faster (#1406).
- A long file that declares many names in one scope, such as a Python module of constants, is checked much faster (#1406).
- A long JavaScript or TypeScript file with many top-level constants that hold objects is read much faster (#1406).
- `ward:swift/server-side-request-forgery` no longer reports the file URL that a bundle gives for a resource, as
  `Bundle.main.url(forResource:withExtension:)` or `Bundle.module.url(..)`, read with `Data(contentsOf:)` (#1406).
- A Kotlin star import (`import b.*`) is read, so the type facts resolve the classes it brings; before, the header's
  line end hid the star and the import resolved nothing (#1375).
- `ward:kotlin/class-data-abstraction-coupling` counts only a concrete class that the file declares or a call that the
  type facts resolve to a constructor, so an imported function with a capitalized name is not counted, and it reports
  no `low` findings (#1375).
- `ward:kotlin/function-name` allows underscores in the name of a test function, and a factory that returns the object
  or a subtype declared in its file of its name, and is now in the `strict` preset (#1375).
- `ward:kotlin/method-overloading` counts overloads by receiver type and name, so extensions of one name on different
  types are not overloads of each other (#1375).
- `ward:kotlin/k-doc-references-non-public-property` skips a link that also names a public function, class or object of
  the class (#1375).
- `ward:kotlin/illegal-block-tag` reads the tags only of a KDoc that documents a declaration, so a KDoc that a build
  plugin reads before a call is left alone. A KDoc before a `companion object` counts as one of a declaration (#1375).
- `ward:java/return-missing-nullable` skips a `return null` after a call that never returns, and reads type facts for
  it. A method of a `final` class that always throws counts as never returning, also for `ward:java/return-nullable`
  (#1375).
- A warm run of a TypeScript or JavaScript project no longer misses a change that types depend on: a global `.d.ts`
  file or a script it references, the declarations of an installed or linked package, the target of a `tsconfig.json`
  path, `noUncheckedIndexedAccess`, and the file that a `require` of a workspace package names (#1399).
- A warm run of a TypeScript or JavaScript project no longer misses a change of a file that is not analysed but that an
  analysed file imports, directly or through others, such as one that `[exclude] paths` leaves out (#1399).
- A file that joins several recent or rare forms of TypeScript, JavaScript, Vue, C#, Python, Java or Rust is read where
  one form used to make the other a syntax error, such as a C# `union` next to an `allows ref struct` constraint, or a
  Rust file with more than 16 closure parameters that have an attribute. A Java `final` after a comment that
  ends in the word `case` is read, so `ward:java/final-local-variable` no longer reports that variable (#1398).
- A file over the work limit that is one long chain of operators no longer ends the run with a stack overflow, and a
  dense Swift file over the limit is listed as `too-complex`, not reported as "syntax nests too deeply to parse" (#1299).
- A warm run of a Java or Kotlin project no longer misses a change of the Java release, of the JDK or of the list, jars
  and class directories of `java-classpath` (#1406).
- `ward:python/html-injection` treats `urlencode()` with no argument as encoding the object it is called on, so a
  copied `request.GET` encoded and marked safe is not reported (#1375).
- `ward:python/zip-without-explicit-strict` reports only from Python 3.10, and not `zip` over `itertools.count`,
  `cycle` or `repeat` without `times`. A project that declares no Python version gets no findings (#1375).
- `ward:python/try-except-in-loop` reports only when every handler ends in `break`, `return` or `raise`, and only up
  to Python 3.10. A project that declares no Python version gets no findings (#1375).
- `ward:python/private-member-access` accepts an object of the enclosing class and `_get_current_object` (#1375).
- `ward:python/misplaced-bare-raise` accepts a bare `raise` under a test of `sys.exc_info()` (#1375).
- `ward:python/first-word-uncapitalized` accepts a docstring that opens with an assignment (#1375).
- `ward:python/type-check-without-type-error` accepts a test for a sentinel of the file (#1375).
- A crash of the Swift parser, or a parser thread that could not start, was reported as a syntax error of the file; it
  now fails the check like a crash of any other parser.
- After a parser crashed on a file, later checks could take that failure, or findings made without the file, from the
  cache instead of parsing it again.
- A parser that crashed only while the rules over the whole project read a file left the file out of a check that
  could pass; the check now fails.
- A parser that crashed on a file while the project was being indexed ended the whole check with exit code 101 and no
  report. The file is now an error of the check, the other files are analysed, and nothing made without it is read by
  a later check that can parse it. A TypeScript or JavaScript project with a file that always crashes the parser
  analyses every file again in each check.
- `ward:csharp/reserved-exception-type` no longer reports a general exception built as the inner exception of another
  exception, such as `new OrderException("m", new Exception("x"))` (#1409).
- `ward:typescript/abbreviation-as-word-in-name` and `ward:javascript/abbreviation-as-word-in-name` accept an
  upper-case constant name with leading underscores or `$`, such as `__BUILD_LABEL` (#1409).
- `ward:python/magic-number` accepts a single digit compared with a local variable that only ever holds `len(..)`, as
  it accepts `len(value) == 3` (#1409).
- The Swift naming rules, such as `ward:swift/local-final-variable-name`, read an escaped name without its backticks, and
  `ward:swift/discouraged-optional-boolean` is silent on a `Bool?` that a protocol of the Swift standard library requires
  in the signature of a method, such as `encodeIfPresent(_:forKey:)` (#1409).

## [0.14.0] - 2026-12-26

### Added

- `ward hotspots` ranks the files by how often they change times how complex they are (#1295).
- `preset-version` in `ward-rules.toml` keeps a preset at the rules it had in one Ward release, so an upgrade adds no
  findings until you raise it; `ward init` writes it (#1257).
- The formats of `ward.toml` and `ward-rules.toml` are stable from this release: a key that changes name keeps working
  for at least one minor release, with a warning on stderr (#1257).
- `[exclude] paths` in `ward-rules.toml` leaves files out of every rule and of `ward format`.
- `[target-version]` in `ward-rules.toml` sets the language version that rules read, in place of the one in the build
  files.
- `[cache]` in `ward.toml`, and `WARD_CACHE_DIR`, move the analysis cache so that checkouts and CI runners share it, and
  limit its size.
- The `ward` gate reads the `<script>` blocks of `.vue` files.
- `no-restricted-globals` for TypeScript and JavaScript reports the globals a project forbids, per folder.
- `ward check --rule <id>` lists only the findings of the rules you name, and the reports count the findings per rule.
- `tsc`, `vitest` and `stryker` checks need no `command`, and take a `directory` in a monorepo.
- The `cargo-mutants` gate takes a minimum per package, and a list of equivalent mutants with a reason for each.
- A file of more than 1,000,000 syntax nodes is not analysed; it is listed as `too-complex`.
- Usage metrics that are sent only if you agree, and only by a build that has an address for them. `ward telemetry` shows,
  turns on and turns off (#1360).

### Changed

- Security rules on very large projects take far less time and memory: for each file they read the methods
  the file names, and no longer every method its dependencies reach (#1300).
- The TypeScript type rules read the standard library of the installed `typescript` package, whose files
  open with a licence that Ward stopped at: arrays, dates, `Math`, `Promise`, the DOM and `Uint8Array`
  now have their types, also behind an alias or a call. With them, a local name hides the global of the same
  name, an overloaded call such as `reduce` has a type only when its arguments decide the overload, a test
  narrows `any` only when it names a type, and `a?.b()` may be `undefined`; what a `for` ... `of` goes
  through is no test (#1341).
- `unbound-method` leaves `x.method!.call(y)` alone, and `only-throw-error` a property typed `Error | null` and
  an error joined with other members (#1341).
- Five Java rules are opt-in, because with project types they report too much correct code or nothing shows that they
  are precise: `ban-serializable-read`, `byte-buffer-backing-array`, `close-resource`,
  `dmi-collections-should-not-contain-themselves` and `lock-not-before-try` (#1373, #1375).
  Name a rule in `ward-rules.toml` to keep it. `ward:java/untrusted-deserialization` still reports data from outside
  that is deserialized.
- `ward:java/field-no-init` accepts a field that a method named `init...` always gives a value that is not null, and
  one that a `@PostConstruct` method sets; `method-no-init` accepts the second too (#1375).
- `ward:java/lock-not-before-try` leaves `lock()` alone when it opens the `try` whose `finally` releases the same
  lock, and `ban-serializable-read` a read in `readExternal` of an `Externalizable` (#1375).
- `ward:java/close-resource` reports a stream of `Files.lines`, `list`, `walk` or `find` that is never closed (#1375).
- Six Java rules no longer report test code: `byte-buffer-backing-array`, `close-resource`,
  `dmi-collections-should-not-contain-themselves`, `java-util-date`, `string-case-locale-usage` and
  `thread-priority-check` (#1375). The rule parameter `test-code = "skip"` now works for Java.
- `ward:java/java-util-date` accepts a `Date` that a private method makes only for calls that ask for one (#1375).
- `ward:java/use-locale-with-case-conversions` and `string-case-locale-usage` are opt-in: `dm-convert-case` reports the same
  calls, also where the type of the receiver is unknown, so one call gives one finding and not three (#1375).
- `ward:rust/unused-assignments` leaves a `let` alone whose initializer branches inside a loop, and every name that
  starts with `_`; `ward:kotlin/unused-private-field` the constructor properties of a data or value class, and the
  properties of a `@Serializable` or `@Parcelize` class, which generated code reads.
- The Java charset rules leave `"".getBytes()` alone: an empty text has no bytes in any charset (#1373).
- `ward:java/law-of-demeter` is opt-in: with project types it also reports ordinary lookups in a tree or
  document (#1373). `ward:java/bc-unconfirmed-cast` leaves `(Sub) this` alone in an abstract class that only
  `Sub` extends (#1373).
- `ward format` writes `}?` after a Rust block without a space, as rustfmt does.
- C# files that use `await` as a name outside async code, or a tuple-typed `partial` or `required`
  member beside a name spelled `partial` or `required`, no longer fail with a `syntax` error, and the
  `syntax` finding sits on the first token the parser could not accept (#1333).
- The C# type rules know more types: strings behind `using static`, `!`, `??`, ranges, `switch`
  expressions, tuples and `var (a, b)`, `out var`, `is string s`, `ToString()` and more of the
  library; `string-search-without-comparison` reports `x?.IndexOf("..")`,
  `index-of-contains-comparison` reads `0 <= x.IndexOf(y)`, and `dictionary-keys-contains` reports a
  bare `Keys.Contains` in a class that derives from a dictionary (#1334).
- The C# `flag-parameter-only-selects-branch` rule reports constructors, overloads a call tells
  apart, flags combined with `&&` or `||` in a condition, and calls written `x?.M(true)`, with a
  namespace or through `using static`; types of the same name are told apart by namespace (#1338).
- `zombie-processes` also reports a child spawned on a command held in a variable, thrown away with `_ =`, or
  moved or spawned into a struct that has no `Drop` and that nothing waits on, wherever the struct is declared (#1329).
- `manual-clamp` also reports constant bounds that are floats, computed, `static` or imported from another file,
  where the lower one is no greater than the upper one, and reads them from the compiler's facts (#1327).
- `tests-outside-test-module` leaves alone a file that only a `#[cfg(test)] mod x;` of its parent makes test
  code, an integration test under `tests/`, and a module under `#[cfg(all(test, ..))]` (#1349).
- The strict Swift smell rules report more (#1358): a flag parameter also when its caller reaches the
  method through a singleton, a factory, a closure, the element of an array or an inherited method;
  commented-out code with any amount of prose around or inside it; and a pasted block whose copies
  call the same members on other variables.
- `file-length` counts from the first line of code in every language: Kotlin, TypeScript and JavaScript
  no longer count the comments above it, as the other languages already did (#1331).
- The C# security rules follow untrusted data into methods of other files, through fields, properties,
  primary-constructor parameters and interfaces with one implementor. A call through an interface or a
  base class with one implementor is followed into it in every language (#1336).
- The C# security rules also follow data into inherited members and `base.` calls, extension methods,
  `using static` types, type aliases, fields of another part of a `partial` class and receivers that a
  factory returns. The `csharp-types` log event counts the type references of declarations that
  resolve and that do not (#1336).
- `ward check --format json` gives every finding a `certainty` (`high` or `low`) and always writes
  `findingsLow`, so `findingsTotal - findingsHidden + findingsLow` is the length of `findings` when
  the list is not truncated (#1330). `confidence` stays on low findings.
- `ward check --verbose` logs an `event=stage_timing` line per stage of the analysis run (#1330).
- `ward init` no longer offers Clippy for Cargo projects: the `cargo-clippy` gate is gone, and Ward's
  Rust rules (the `ward` gate) replace it (#1237, #1257). An existing check whose command runs
  `cargo clippy` keeps running, as a plain command check.
- `ward:python/method-hidden` no longer reports a `declared_attr`, `hybrid_property` or
  `cached_property` that the class also assigns (#1317).
- `ward:python/unused-attribute` reads a parameter annotation written as a string as the type of the
  attribute that stores it (#1351).
- `ward:python/isinstance-number-accepts-bool` also reports positive guards followed by `return None`,
  `while` conditions, comprehension filters and `all`/`any` over the check (#1352).
- `ward:python/possibly-used-before-assignment` follows more of what Python does: names bound by
  `with`, loops or nested blocks of a `try` and read anywhere unguarded in its `finally` are reported,
  as are names bound under `contextlib.suppress`; names a loop that runs has bound are not (#1313).
- TypeScript and JavaScript type-aware rules know a typed array that comes from a call or a type
  alias, so `require-array-sort-compare` stays quiet on its `sort()`, and `while (1)` is an endless
  loop as `while (true)` is (#1341).
- A TypeScript name has the type that the tests around a use leave: discriminated unions, enum
  members, `!==`, `typeof`, `instanceof` and type predicates. `no-unsafe-type-assertion` also reports an
  assertion that adds a required member to the type of a value a guard narrowed (#1309).
- TypeScript and JavaScript projects with installed packages are analysed much faster: the file an import
  names is looked for once per folder, not once per name that comes through it (#1300).
- `boolean-flag-parameter` counts calls in files that import the function or the class, and reads a
  function wrapped in a call, an unnamed `export default` arrow and `export =`. `commented-out-code`
  reports code next to a `TODO` or a line of prose (#1343).

- Fewer style rules in the presets (#1392). Name a rule in `ward-rules.toml` to keep it where it was.
  - `strict` and no longer `standard`: `line-length`, `magic-number` and `need-braces` for TypeScript and JavaScript,
    `consistent-type-imports` and `missing-javadoc-type` for TypeScript, `ward:csharp/identifier-underscore` and
    `ward:python/missing-function-docstring`.
  - Opt-in for TypeScript and JavaScript: `sort-keys`, `no-undefined`, `no-ternary`, `no-underscore-dangle`, `id-length`,
    `capitalized-comments` and `use-exports-last`.
- `ward:swift/line-length` allows 120 characters instead of 100, and `line-length` for TypeScript and JavaScript leaves
  imports, re-exports and lines with a URL alone (#1392).
- The first check of a large TypeScript or JavaScript project takes less time: the data-flow analysis shares what it
  knows of the project's methods instead of copying it for each method and reads only the text it compares, and Ward
  reads the files and works out their types on every core (#1393).
- A check of a large Python or C# project takes less time, a second one too: Ward indexes the classes of the project on
  every core, reads the class headers and imports of each Python file once, and the Python class rules read the head of
  a class instead of its whole text at each method and call (#1386).

### Fixed

- `ward:swift/no-empty-block` accepts an empty `deinit` that writes its isolation (`nonisolated`,
  `isolated` or a global actor such as `@MainActor`): that alone decides where the stored properties are
  released.
- `ward format` formats code that it refused as changed or not stable: Python files with an emoji before a `#` or a
  backslash, TypeScript with braces in the text of a template, `-?` and `+?` in mapped types and an object return type
  after a trailing comma, Rust ranges after a float such as `0.`, and Swift ranges such as `0... {`.
- C# files with a typed `foreach` deconstruction, `x is null || x?.Y`, a `var (a, b)` arm or `#` in an interpolation
  format, and Swift files with `nonisolated(nonsending)`, `sending @isolated(any)` or an extension of an optional type,
  are read in full by the rules and the formatter.
- Four style rules no longer report code that follows their convention (#1391): `capitalized-comments` the lines that go
  on from a `//` comment, and comments for a tool; `ward:java/missing-javadoc` methods with a test annotation;
  `ward:java/google-method-name` a `_` between the parts of a test name; and `magic-number` for TypeScript and
  JavaScript the numbers of a `const`, a `readonly` field or an enum member computed from numbers alone.
- Valid TypeScript is no longer a `syntax` error where a keyword is a name (tuple labels, members such as `in` or
  `abstract`, a variable compared with `<`, as in `n < unique.length`), where generic call signatures follow one
  another without `;`, or where a variance modifier stands in a file with curried generic arrows (#1379).
- Current JavaScript and TypeScript module syntax is no longer a `syntax` error: `type` as an exported name, import
  attributes on `export ... from` and with `assert`, `import defer`, `import source` and their dynamic forms, import
  types in parentheses, and a tuple label named `type` (#1388).
- JavaScript and TypeScript files are no longer rejected for a reserved word as a name in an import or export list
  (`export { x as do }`), a variable named `using` or `as`, a static index signature, or `import("./x")["name"]` as a
  type (#1388).
- JavaScript and TypeScript without semicolons: a line that starts with `[`, `(`, a regular expression, a template or a
  sign is no longer a `syntax` error after an `import` or `export`, a variable with no value, or a class field that has
  no value or ends in an arrow function. A line break or a comment may stand between `export` and `default`, which
  TypeScript files read as two names (#1396).
- Swift security rules follow a call with written generic arguments, such as `Request<Row>(sql: text)`, as the same call
  without them (#1298).
- JavaScript and TypeScript: rare valid forms are no longer a `syntax` error, such as `yield`, `await` or `let` as a
  name, a destructuring target in parentheses (`[(a)] = b`), an HTML comment in a script, `for (using of of)`,
  `import type from from "m"`, `x as bigint < 1`, `<const in out T>`, a no-break space at the end of a line without
  a semicolon, `export default function(){}` with the next statement right after it, `for (f() in a)`, or
  `[infer U extends A ? B : C]`. `import a = b.c` is read as an import (#1397).
- TypeScript and JavaScript: nine rules no longer report correct code (#1384):
  - `constructor-super`: `super.method()` after `super()`.
  - `array-callback-return` reports only calls on a value it knows to be an array.
  - `no-unmodified-loop-condition`: a `yield*` in the condition.
  - `no-unassigned-vars`: `ref={name}` in a file whose JSX creates DOM elements, as Solid does.
  - `use-jsx-key-in-iterable`: the same files, which have no `key`.
  - `no-unresolved-imports`: a name that the `.d.ts` file beside a `.js` file declares.
  - `no-misused-promises`: the test of a promise that may be missing, when its type holds a function.
  - `no-unreachable`: functions and types declared over several lines after a `return`.
  - `xss`: text whose `&`, `<`, `>` and `"` the code of the project replaces with entities; `eval` and
    `new Function` still report it.
- The `dependency-trust` check runs again. Since 0.13.0 it only said that it was not available in the
  Rust build and failed, also in a project set up with `ward init --preset agent`. It reports
  `ward:deps/unknown-package` and `ward:deps/minimum-release-age` for every ecosystem, reads
  `minimum-age-days` and `internal`, and refuses both keys on any other check. A PyPI pin that writes a
  version differently from the registry (`1.0` for `1.0.0`) now gets its date, and an unlisted NuGet
  version is listed as not checked, no longer trusted for the year 1900 that nuget.org gives it.
- Kotlin files parse with a definitely non-null type (`T & Any`), and Java files with a record pattern
  whose type is a qualified name (`o instanceof Outer.Some(int number)`), in `instanceof`, in `case` and
  nested. Each was a syntax error, so no rule ran on the file (#1377).
- Swift files parse with `nonisolated` on a type, extension or type alias, `isolated deinit`, `for var`,
  `await !ready()`, `total += try make()`, an attribute that names a member of a generic type
  (`@FocusState<Int?>.Binding`), an attributed type in parentheses and a `#!` first line. Each was a
  syntax error, so no rule ran on the file (#1378).
- A Swift property created from one with the same name (`let shared = Panel.shared`) no longer ends the run
  with a stack overflow when another file calls a method with a `Bool` parameter through it (#1389).
- `ward:java/unit-test-should-use-test-annotation` and `ward:java/j-unit4-test-not-run` no longer report the
  tests of a JUnit 3 class, which its runner finds by their name, nor a class called `...Tester` (#1390).
- A default of a Python 3.13 type parameter (`class Flow[T: int = int]`, `[**P = []]`, `type Pair[*Ts = *x]`) is no
  longer a syntax error, and an import used only in a default is not reported as unused (#1380). A type parameter, or an
  annotation of a generic method, now sees the names of its class, so they are not reported as undefined; an import
  used only in a quoted bound is not reported as unused; and `ward format` writes a bound as `T: int`, not `T:int`.
- C# arrays of tuple types in patterns and conversions, `_` as a query range variable and C# 15 `union` declarations no
  longer make a file a syntax error, and `tuple-element-names-required` no longer reads a tuple in an expression (#1381).
- A call to a function of the same Python file that always raises or exits, with no `NoReturn`
  annotation, now ends its branch, so `possibly-used-before-assignment` and the other flow rules no
  longer follow the path past it. An `await` of such an `async` function counts too (#1385).
- Rust: a macro named as a primitive type, such as `str![["text"]]`, and a type with a visibility in an
  `extern` block, such as `pub type Opaque;`, are no longer syntax errors (#1382).
- Rust: `drop-non-drop` and `forget-non-drop` no longer report a `HashMap`, a `HashSet` or any other value
  that holds a type Ward does not know (#1383).
- Rust: a `break` takes its whole value when it starts with a parenthesis or an operator, as in
  `break (n).min(top)`, so `unreachable-code` no longer reports the code after the loop, and
  `break [a, b]` and `break &mut x` are no longer syntax errors (#1383).
- A Turborepo member whose `ward.toml` is missing, does not parse or does not have the profile of the run
  stops `ward check` before any gate runs, and the message names the member; before, the run failed only
  after the root's analysis (#1387).
- `ward init` on projects as they are created today:
  - Python: a tool declared without a version, or with a range that admits the version Ward verified (`mypy`,
    `pytest>=8`), no longer stops init. The version in `uv.lock` or `poetry.lock` decides when there is one.
  - Gradle: a root with only `settings.gradle(.kts)` is the project, not its `app` module; modules that apply `java` or
    `application`, or get their plugin from a convention plugin, get the coverage and mutation settings; the coverage
    task works with the configuration cache; and the report is written in every run, so a second `ward check` no longer
    fails with a report of an earlier run. In a build that an earlier Ward set up, add
    `outputs.upToDateWhen { false }` to `jacocoTestReport`.
  - Maven: a module with its own or its parent's `<sourceDirectory>` counts as a module with Java sources.
  - Vite 8: init adds Vitest 5.1.2 instead of 4.1.11, which npm before 11.6 cannot install, so init failed on a new
    Vite project with the npm of Node 22. A failed install now shows what the package manager printed.
  - TypeScript 7: init adds Stryker 10.2.0, because 10.1.1 fails on it.
  - Python: a package that `uv init --package` or `poetry new` has just created is a uv or Poetry project, not pip.
  - `--gate ward` and `--gate ward-format` are accepted with a preset, which brings both, and without one the message
    says so instead of "Unknown quality gate".
  - The Git quality hooks print the readable report instead of JSON. Run `ward init --quality-hooks` again to refresh
    the hooks of a repository.
  - Init prints which folder it configures when you start it in a folder below the project, and its messages no longer
    name only Maven and Gradle.
- Findings on the projects that the usual generators write:
  - The unused-export rules no longer report the exports a framework reads by name: pages and layouts of Next.js, and
    the route files of SvelteKit, Remix, React Router, Astro and Gatsby.
  - `use-semantic-elements` leaves `role="presentation"` and `role="none"` alone.
  - `ward:swift/custom-import-order` sorts the `@testable` imports as a group of their own.
  - `ward:kotlin/spread-operator` leaves the arguments of `main` alone, as in `runApplication<App>(*args)`.

## [0.13.1] - 2026-12-16

Ward 0.13.1 covers the rule catalog of every language with native rules, adds type-aware rules for
Rust and C#, and makes findings more precise: a rule that cannot be sure says so, and a finding with
low confidence never fails a gate. Cold runs use less CPU and memory than 0.13.0 on most projects.

### Added

- **Native rules for the planned rows of each language's rule catalog** (#1084, #1086, #1087, #1088,
  #1089, #1090, #1091, #1092). Several hundred new rules cover the Python, Java, Kotlin, TypeScript,
  JavaScript, Swift, Rust and C# rows that were planned, so a project no longer needs an external
  lint check for them. Rows that duplicate another rule were folded into it, and rows that do not
  apply to a language are marked as such. Rules that another rule already covers stay out of the
  presets.
- **More security rules** (#1085). Every row of the security catalog has a status in every language,
  and the gaps of the CWE Top 25 are filled: cookie, CORS, CSRF, token, TLS version, weak cipher and
  mode, password hash, SQL, NoSQL, XPath, LDAP, template and expression injection, and cloud
  infrastructure settings, with a rule or a documented reason for each language.
- **Rust type facts and the Rust rules that read them** (#681, #682, #683). Ward indexes the items
  and modules of a Rust project and types expressions, patterns, trait paths and std paths, so the
  Clippy-style rules that need a receiver or argument type run natively. Rules that syntax, scopes
  or flow can decide, and the `Cargo.toml` rules (common metadata, duplicate crate versions, feature
  names, wildcard dependencies), are native too. The rows that still need name resolution are
  tracked in #1247.
- **C# type-aware rules** (#677, #678, #679, #680). Ward has a native C# type resolver for
  declarations, namespaces, usings and partial types, a table of the .NET library types, resolved
  calls with overloads, constant values, base classes, and the project's frameworks, implicit usings
  and settings. On it run the design, usage, performance, reliability, globalization, code-style and
  documentation rules of the .NET analyzers, a set of flow rules over method bodies (a disposable
  lost before it is disposed, among others), and new C# security rules (archive path traversal,
  DataSet XML reads, antiforgery and HTTP verb, constant IV, SAS, weak protocol choice, HTML, XML and
  XAML injection). A rule that reads types stays silent when it cannot resolve one.
- **More Java rules** (#932, #1087). Rules added to the reference tools this year, plus switch forms,
  declarations, date and time calls, logging, injection modules, JUnit, Guice and test libraries,
  nullness annotations, Javadoc tags and security settings.
- **Java taint across files** (#639). The taint analysis follows a flow through callers, static
  fields, getters and `this.other.f`, and reports it at the sink's file.
- **`fail-on = "error" | "warning"` for `uses = "ward"` checks.** With `fail-on = "warning"` a
  confident warning fails the check too; the default stays `error`. Ward's own crates now run with
  it, and their findings are fixed (#1237).
- **Findings carry a confidence** (#1029, #1030). A rule that decides from a name it cannot resolve,
  or from a shape that the target language may change, reports low confidence; low-confidence
  findings never fail a gate and never reach an agent. A type rule whose type is unknown stays
  silent instead.
- **Precision measured per rule** (#1031, #1033). Every language has pinned corpora with a labelled
  sample of 20 findings per rule and a minimum precision per preset; a rule below its minimum was
  fixed at its root cause or moved out of the presets.
- **A per-pull-request corpus check in CI** (#760). A pull request that changes a rule runs the
  corpus counts of that rule and fails when they differ from the committed report.
- **The edit and turn-end hooks show the findings to the agent** (#1245), so the agent fixes what
  failed without running the check again. The guides for Spring Boot, Django, FastAPI and Vite with
  TypeScript, an FAQ and Spanish Getting started pages are new on the website (#159-#164).
- **The `crap` gate measures Rust and C# functions, members of every build module, and runs on
  Ward's own repository** (#1223-#1229). `ward init` offers it for Cargo and .NET projects and reads
  the coverage report init configured. The docs list the complexity measure and report of each
  language, and a contract test fails when a supported language has no function measure.
- **Architecture rules** (#1195, #1196, #1200). A class written with its fully qualified name and no
  import is no longer a dependency; a selector can capture a folder name and reuse it in the target,
  so one rule serves every feature; a rule can require that each table has exactly one JPA entity.

### Changed

- **Less CPU and memory in cold runs** (#1080, #1217, #1218). Against 0.13.0, cold runs use 4 to 27 %
  less CPU on most projects and peak memory is 13 to 52 % lower. The project phase of Java
  cross-file taint shares graphs, reads facts from a catalog built once, keeps node fields compact
  and frees its temporaries. C# and Rust runs cost more than before because they run many more
  rules: 478 C# rules against 37, and 828 Rust rules against 97.
- **Lower peak memory on large Java projects** (#1207). The taint preparation keeps its graphs
  compact and holds no syntax trees of files no rule reads, so peak memory on projects of 1,500 to
  3,500 files drops by about half.
- **Very large and minified files are skipped and counted** (#1198, #1199). A source file over 1 MiB
  is not analysed and is listed as `too-large`, with its size and the limit; a file named by `--path`
  or an agent edit fails the gate instead of passing silently. Scripts with a trailing source map
  comment, or long lines and few code words, count as minified. The `ward` gate summary and the JSON
  report how many files were analysed, read from the cache and skipped, by reason.
- **`ward init` names only the project's languages and layers** (#1246). The generated files list the
  languages the project has, and the controller and repository layers are written only where they
  fit.
- **Unresolved types read as unknown.** A type rule reports nothing for a type it cannot resolve
  rather than a low-confidence finding, which flooded Java runs; type aliases are expanded in the
  type facts.
- **Rules match the syntax tree, not the text** (#1032). The remaining forbidden-node text patterns
  of the Java, Kotlin and other rule files are shapes now, and the native regex checks were reviewed.
- **Rules moved out of the presets** until a corpus run gives their precision, or because another
  rule already reports the same finding (`utf8-string-literal` is opt-in, for example). Three new
  Java rules are opt-in because the strict preset already asks for the opposite:
  `unnecessary-final` (against `final-parameters`, `final-local-variable` and
  `final-pattern-variable`), and `at-least-one-constructor` and `missing-ctor` (against
  `unnecessary-constructor`).
- **`comment-default-access-modifier` skips test methods** and the members a test framework calls
  (`@Test`, `@BeforeEach`, `@VisibleForTesting` and the like), which are package-private by
  convention. **`final-pattern-variable` reports `instanceof` patterns only**: Ward cannot parse
  `case final T x` yet, so a `case` label could not comply.
- **Four TypeScript and JavaScript rules are opt-in** because they clash with the rest of the strict
  preset or with a project's module system: `one-var` (against `multiple-variable-declarations`)
  and `no-common-js` (a CommonJS project cannot comply). `class-methods-use-this` skips decorated
  methods, `visibility-modifier` accepts `protected readonly` fields (Angular templates read them),
  `capitalized-comments` accepts Ward's `managed-by` marker, and the generated Stryker config keeps
  its keys sorted.
- **Generated sources are skipped by one function** in the gate and the corpus tests, and scripts
  that open with a third-party library banner count as vendored (#973).
- The `ward` gate reads the Python `noqa` comment for unused imports as a project suppression and
  lists it apart (#974).
- The `vulnerabilities` gate says which configuration a vulnerable package comes from (#949), and
  Gradle findings point at a build file that exists (#1071). Ward says which gates run the project's
  build tool, and `vulnerabilities` has a lockfile-only mode (#980).

### Fixed

- The TypeScript type rules read `noUncheckedIndexedAccess`: where a project sets it, `list[i]` may be
  `undefined`, so `no-unnecessary-type-assertion` no longer reports the assertion that removes it.
- The C# `flag-parameter-only-selects-branch` rule no longer takes `p->M(true)`, a call through a pointer to
  another struct, for a call of the enclosing type's own method (#1338).
- **False positives from the corpora of every language** (#1215, #1238-#1244). Rules no longer report
  the shapes they do not describe:
  - Kotlin: annotations above a declaration, bracketed `@param` names and names in their own
    initializer (#1238).
  - Swift: a freestanding macro with attributes parsed as a declaration, and several parser and
    formatter gaps (#1239).
  - C#: `if`/`else` assignment pairs that hold a preprocessor directive, the `List`/`IList` overload
    choice, deserialization (high only when the setting is written in the call), cleartext URLs, and
    shapes of the new typed rules (#1240, #1232).
  - Python: registered callbacks and reStructuredText titles in the parameter and docstring rules,
    `assert` inside test functions, and name-based rules without evidence in the file (#1241).
  - Rust: a borrowed receiver in `return-self-not-must-use`, a number type's method cast to a
    function pointer, and rules that guessed from a method name on an unseen receiver (#1242).
  - JavaScript and TypeScript: JSX components, shadowing loops, browser and dynamic-import scripts,
    framework route files, declaration merging, `xss`, `log-forging` and `cleartext-transport`
    (#1243, #1244).
  - Java: five rules found by the corpus run, and Java security rules that reported a request value
    checked with `equals` against constants, a required regex group after `matches()`, or a
    `computeIfAbsent` followed by `get` (#1208, #1209, #1211).
- **Java rule false positives** reported by users (#938, #1020, #1061, #1063, #1064, #1065, #1067,
  #1069, #1070): guarded `substring`, ORs of non-negative byte constants, method references in
  `case` labels, `return field++` in an anonymous class, `Pattern.LITERAL`, `return null` in an
  `Optional.map` lambda, field writes next to a same-name local, and `equals` of a subclass or a
  nested class.
- **Secrets and Python** (#1212, #1213, #1214): `ward check` no longer panics on an f-string with a
  multi-byte character before a placeholder; `generic-api-key` no longer reports time-zone names or
  GPG fingerprints; `path-injection` no longer reports UUID or Enum route parameters and paths
  checked with `is_relative_to`.
- **Taint** now treats a `Yaml` made with a `SafeConstructor` as safe, hex and Base64 text as clean
  for header splitting, and values that only fill the query of an address as clean for
  server-side request forgery.
- **Git hooks no longer leak `GIT_*` variables into the git commands Ward starts.** Pushing from a
  linked worktree ran Ward's checks with `GIT_DIR` set, which made them act on the wrong repository.
- A Swift view-model data-source file is analysed (#993), and the style and project-policy rules
  have the right category (#972).
- A workspace glob with a negated character class matches as it did in 0.12.x.

### Known limits

- Rust warm runs use about 25 % more CPU than 0.13.0, because the Rust type facts parse every file
  of the project on each run. The next release caches them per file (#1249).
- Clippy still runs next to Ward's Rust rules until Rust name and type facts land (#1248); the rows
  that need them are listed in #1247.
- The rule rows that need facts Ward does not have yet (#1222, #1230-#1236, #1247) and the other
  issues not done in this release move to 0.14.0.

## [0.13.0] - 2026-12-10

Ward is now a single native Rust binary. It needs no JVM to run, starts at once, and is built and
released from the Cargo workspace; the Java implementation, the jar and the GraalVM native image are
gone (#1060). The rules, presets, configuration files and command line stay the same, and the rule
fixtures give the same findings as 0.12.4.

### Added

- **`ward check --timings` and `--trace-file <path>`** (#1194). `--timings` ends stderr with the time
  of each phase of the `ward` gate, the files analysed and read from the cache, and the 10 slowest
  rules and files; `--trace-file` writes the run in the Chrome trace event format for
  ui.perfetto.dev. Both hold paths, rule ids and times only and leave stdout alone.
- **Progress and slow files on large projects** (#1190). On a terminal, the `ward` gate shows the
  files done of the total on stderr, and a file that one rule holds for 30 seconds is named with
  that rule in a warning.

### Changed

- **Ward is one native executable per platform**, downloaded from the release archives. Running it
  no longer needs Java 25 or `java -jar`. Ward still configures and checks Java, Kotlin, Maven and
  Gradle projects as before.
- **New platforms: macOS Intel, Linux aarch64 and Windows ARM64.** The releases now publish
  `ward-macos-x86_64.tar.gz`, `ward-linux-aarch64.tar.gz` and `ward-windows-aarch64.zip` next to
  the Linux x86_64, macOS Apple Silicon and Windows x86_64 archives, and `install.sh` and
  `install.ps1` pick them on those machines. 0.12.x had no macOS Intel binary, because GraalVM has
  no macOS x64 release, and Windows ARM64 ran the x86_64 binary under emulation.
- **`--jobs` defaults to `auto`.** The `ward` check analyzes files on one thread per
  processor unless `--jobs` or `WARD_JOBS` says otherwise, and the checks of a run now run one after
  another. In 0.12.x the default was 1, and `--jobs` also ran several checks at once.
- **Multi-module projects are analysed in full.** 0.12.x looked up classes and `package-info.java`
  only under `<root>/src/{main,test}/java`, so the types of other modules were unknown to the rules
  that need them. 0.13.0 resolves them in every module, so it may report real findings in a
  multi-module build that 0.12.x missed.
- **An edit re-analyses only the files that read what changed** (#1201). The analysis cache key
  of a file holds what it reads from other files (signatures, the calls and checks of the methods
  it can reach, and their taint summaries), not their whole text. On a Java project of about 8,900
  files, an edit inside one method body re-analyses 191 files instead of 5,180, with the same
  findings as a run without cache. TypeScript and JavaScript files, and files whose analysis reads
  whole bodies of other files, still key on the text of the files around them.
- **The second run of an unchanged project reads everything from the cache** (#1080). A project
  with Swift files and a file with a taint finding were analysed again on every run.
- **Very large projects finish in a known time** (#1190). Taint summaries are computed once per
  rule for the whole project, and what no rule specification changes is prepared once per file:
  on a Java project of about 8,900 files the time per 1,000 lines is 2.7 times that of a
  1,000-file project, where it was 7.6 times, with identical findings.
- **Minified scripts are skipped** (#1197). The `ward` gate leaves out a `*.min.js`, `*.min.mjs` or
  `*.min.cjs` file, or one whose long lines are dense code, and lists it under skipped files in the
  text and JSON reports. A file that `--path` names or an agent edited is always analysed.
- The update check after interactive commands works as in 0.12.x (at most one lookup a day, cached
  in `~/.cache/ward/update-check`, off with `WARD_NO_UPDATE_CHECK`, in CI and without a terminal),
  and `ward check --offline` now turns it off too.
- Proxies are read from `HTTPS_PROXY`, `HTTP_PROXY`, `ALL_PROXY` and `NO_PROXY` instead of the JVM's
  `https.proxyHost` settings.
- The rule pairs that contradict each other are listed in
  `crates/ward-analysis-engine/resources/rule-conflicts.txt`. A `ward-rules.toml` that selects both
  rules of a pair, such as `java.array-trailing-comma` and `java.no-array-trailing-comma`, is still
  rejected with a message that names the pair and says why no code passes both (#711).

### Fixed

- **Fewer false positives and parser gaps, found by running 0.13.0 on public Java, Kotlin, Android, Python, Swift, TypeScript and JavaScript projects** (#1167). Over a hundred rules and parser cases, each with a fixture that keeps the fix: among them `close-resource` on in-memory streams, try-with-resources wrappers, borrowed and registered streams; null-flow after `if (x == null) throw` and `Objects.requireNonNull`; overload calls in `infinite-recursion`; Java POSIX regex classes; Kotlin annotated function types and trailing commas; the walrus in Python conditional expressions; Swift attributes, `throws` and `rethrows`; a raw `>` or `}` in JSX text in `.js` and `.jsx` files.
- **The `ward` gate no longer hangs on a method whose null check sits in a loop after a `catch` inside `try`/`finally`** (#1184): the backward null-flow analysis now always converges. Taint preparation is shared per file and skipped for rules whose sinks the file never names, so a 1,050-file Java project takes 52 s and a medium one uses about 40 % less memory.
- The analysis cache key includes the identity of the running binary again, as in 0.12.4, so a rebuilt binary of the same version never reads another build's results.
- `.mts` and `.cts` files are analysed as TypeScript; they were not read at all (#1013).
- `typeof import(...)` as a type argument, `import("m").Shape<T>`, JSX text with several bare
  ampersands, outer variables captured in object methods, getters and setters, and a
  `pnpm-lock.yaml` that starts with `---` are read correctly (#1191, #1192, #1193).
- The `ward` gate leaves generated C# files (`*.Designer.cs`, `*.g.cs`, `*.g.i.cs`, or an
  `<auto-generated>` header) out again, as the configuration page and 0.12.x do.
- **A command gate creates the folder of the report it names again, as 0.12.x did** (#1082): `--output-path` and `--report-path` arguments such as the Rust coverage command's `.ward/reports/coverage.lcov` no longer fail with "No such file or directory" on a fresh project, because the folder inside the project is created before the command starts.
- `ward:java/dereference-nullable` no longer reports a nullable field in a private helper when every call of the helper in the class is preceded by a check of that field: an early return or throw on null, `requireNonNull`, or an `if (field != null)` around the call, also inside a lambda (#948). This differs from NullAway, which reads each method alone. A helper that is not private, is overloaded or used as a method reference, has a call without the check, or whose caller assigns the field keeps the finding.
- `knip-unlisted`, `knip-files`, `knip-unresolved` and the enum and namespace member checks read the `paths` and `baseUrl` of `tsconfig.json`, with relative `extends` and comments, so an import through an alias such as `@/lib/b` is no unlisted package and its file is reached; an alias that matches no file is reported by `knip-unresolved` (#1035).
- `knip-files` and `knip-exports` treat a source file that a `package.json` script or a `ward.toml` command names, also as `--config=<file>` or from a workspace through `../`, as an entry point, and `.dependency-cruiser.{js,cjs,mjs}` when dependency-cruiser is a dependency or a command runs it (#1036).

## [0.12.4] - 2026-12-03

The `ward` gate finishes on a 2,000-file iOS project, `ward check` runs from the directory you give with `-C` and from a repository that has `ward.toml` but no root manifest, and a file that cannot be read, scanned or resolved is reported as a warning or as not scanned instead of ending a gate with `EXECUTION_ERROR`; plus the false positives, missed findings and parser gaps found by running Ward on more real projects (#931), a `dependency-trust` check for every ecosystem, and fewer security findings that are not weaknesses. Two behavior changes to know: the cache key of the analysis now includes the build time, so a rebuilt Ward never reuses the results of another build, and `self.quote_name` is trusted as an SQL quote only in a class whose base class name ends in `SchemaEditor`.

### Added

- `ward check --verbose` names the stages of the `ward` gate (taint summaries, per-file analysis, project-wide rules) and lists the slowest files with their time, so a slow run shows where the time went (#936). The wait for the shared type-fact lock is not charged to a file, and `--verbose` works when it is typed after the subcommand.
- `ward rules list` now lists the `ward:build/*` rules with their category and presets, and `--category` and `--preset` filter them (#943). A `build-policy` check with no build rule selected warns that it checked nothing and names the rules to include; before, it passed with `0 rule(s), 0 finding(s)`.
- A directory with `ward.toml` and no root manifest is a sources-only project (#989). Ward analyses the languages it finds in the sources and runs the gates that need no build tool; the gates that do (tests, coverage, mutation) are skipped with a warning that names the missing build. Nested builds under the root are read. Without `ward.toml` and a manifest, the message "No supported project detected" now names the directory that was checked.

### Changed

- **The analysis cache key now includes the build time of Ward, besides its version** (#931). A rebuilt Ward, such as a snapshot or a native image built from a branch, never reuses the cached results of another build.
- **`ward check -C <dir>` and a working directory that holds `ward.toml` are the project root** (#988). The search for an aggregator `ward.toml` stops at that directory, and without a `ward.toml` it stops at the Git top-level of the directory; before, it looked up to two levels above and failed.
- The `dependency-trust` check (#933) now covers every ecosystem whose dependency inventory Ward reads: Maven and Gradle against Maven Central, SwiftPM against the GitHub tag of the package, Cargo against crates.io and .NET against nuget.org, besides npm and PyPI. Every package it cannot check is listed with its reason instead of being counted as trusted: a Git, URL, path or snapshot source, a version without a publication date, a SwiftPM host other than github.com, a transitive package the registry does not know. It also checks the projects nested under the root, such as the npm project in `website/`, and prints how many packages it checked per ecosystem.
- The `vulnerabilities` gate no longer fails with an empty list (#941). A failed gate shows every finding that `--severity` would hide, and the text report says how many findings are hidden and names the flag that shows them. A manifest that cannot be resolved is reported as not scanned, and the other manifests are still scanned instead of ending the gate with `EXECUTION_ERROR` (#957).
- The `secrets` gate no longer ends with `EXECUTION_ERROR` on a large binary file or when one rule exceeds its work budget (#956). A file too large to scan and a rule over its work budget on a file are warnings that name the file, the other files and rules still run, and the status comes from the findings. The vendor-keyword secret patterns are cheap on dense text.
- `ward check` skips a file that is not valid UTF-8, for example a binary file with a `.txt` extension, with a warning that names it, and a read error now names the file (#951). Before, one such file aborted the run with an error that named no path.
- `ward init` skips a directory it cannot read during project discovery instead of crashing (#950). It stops waiting for `xcodebuild -list` after a time limit, says why, and does not run it when `--scheme` is given (#935).
- `ward:java/constructor-calls-overridable-method` and `ward:java/mc-overridable-method-call-in-constructor` are one rule, so a call reports one finding, not two (#939). The rule row lists both the PMD and the SpotBugs counterparts.
- `ward:build/dependency-convergence` compares only the runtime classpaths of a Gradle build and reports the lockfile line of a package whose versions diverge (#942). Two versions in the inventory of one configuration no longer count, because Gradle picks the highest one; before, a healthy Gradle build had dozens of findings.
- The analysis reports one finding per rule, position and message (#971). A pattern that matches nested nodes of the same expression no longer repeats the finding.

### Fixed

- The `ward` gate finishes on a project of about 2,000 Swift files (#930, #934, #924). On an iOS project of that size the cold run went from a 2-hour timeout to 61.6 minutes, with 8.85 GB peak memory and no out-of-memory, and a cached run took 26.3 minutes with the same 91,990 findings in both runs. The Swift parser decides the optional result of a function from its arrow, so a generated file with one enum of 1,829 static functions (31,261 lines) parses in linear time; it grew as n^1.7 and took 265 s alone (#934). The cold taint-summary stage finds the methods that a round changed through an index of callers instead of scanning every method per round (#924).
- The `ward` gate no longer grows with the square of the files that share dependencies (#976). The taint analysis followed a call into every method of the project that has the same name and argument count, so a project with many files of one name, such as `get` or `of`, analysed thousands of methods per file; it now reads only the methods that a call can name by their owner, and finds a specification entry by name instead of testing every entry on every call. The findings are the same. A synthetic project of 2,000 files that depend on each other went from 328 s to 77 s on a loaded machine.
- Log messages with a `{0}` parameter, such as the warning of an unresolved `extends` in a `tsconfig`, show the value instead of the placeholder (#975).
- The control-flow graph of a function now ends the path at a call that never returns (#963). In Python that is `assert False` and `assert 0`, `os._exit` and `os.abort` beside `sys.exit`, and a call of a function of the same file annotated `NoReturn` or `Never`; in TypeScript it is a call of a function of the same file declared with the return type `never`. Rules that read the graph, such as `possibly-used-before-assignment`, `ward:typescript/getter-return` and `no-unreachable`, no longer treat the code after such a call as reachable. A function declared in another file is not seen.
- The same holds for a function of another file of the project (#963): `from pkg.outcomes import fail` where `fail` is annotated `NoReturn` or `Never` in `pkg/outcomes.py`, and a TypeScript function declared `: never` in a file that the caller imports by name or as a module. The cache key of a run now carries the never-returning functions of the project, so editing the helper re-analyses its callers. In Python, `self.fail()` and `self.skipTest()` in a class that derives from `unittest.TestCase` (directly or through a class of the same file) and `pytest.fail`, `pytest.skip`, `pytest.exit` and `pytest.xfail` also end the path. A relative import (`from .outcomes import fail`, `from ..x import y`), a re-export through `__init__.py` (`from pkg import fail` where `pkg/__init__.py` imports it from `.outcomes`, at any depth) and a `unittest.TestCase` base class declared in another file of the project are followed too (#963). The project index is read from the files that mention `NoReturn`, `Never` or `TestCase`, or that import a name found that way, so a large project parses a few files for it.

- `ward:python/try-except-raise` accepts a re-raise ahead of a handler of a supertype when the exception classes are declared in other modules of the project (#962): `except NotFound: raise` followed by `except AppError:` is no longer reported when `NotFound(AppError)` is declared in `app/errors.py` and imported by an absolute or a relative path, through a module or a module alias, or through a re-export of the package, however many modules the hierarchy spans. A class of the project is never taken for another of the same name, an unrelated imported class and a re-raise in the last handler are still reported, and a name the project does not declare is still taken to derive from `Exception` only. The rule now reads the scopes of the unit, and the cache key of a run carries the exception classes of the project, so editing a base class re-analyses the files that catch it.

- Security rules report fewer findings that are not weaknesses (#969, #985, #987, #923, #1000). `ward:java/server-side-request-forgery` no longer reports `URI.create` and `new URI`, which only parse, and reports `HttpRequest.newBuilder` instead. `ward:python/sql-string-formatting` and `ward:python/sql-built-from-parameter` ignore identifiers that Django's `quote_name` quotes (on `connection.ops`, a schema editor or `self`) and a `", ".join(["%s"] * len(values))` placeholder list. A `quote_name` alias, such as a name bound to `connection.ops.quote_name` or to one call of it, counts as quoted in its own scope, a call inside an f-string is read like any other call, and a `quote_name` value in a `%(name)s` mapping is not SQL text. A dict whose values are all quoted or fixed strings stays quoted while it grows by literal keys, and a `", ".join(...)` over its items is accepted. `self.quote_name` is trusted only in a class whose base class name ends in `SchemaEditor`. `ward:python/sql-built-from-parameter` follows only text built by an f-string, `+`, `%` or `format`: a value inside another call, such as `insert().values(...)` or `text(...)` with bound parameters, is bound and not reported (#923). `ward:python/untrusted-redirect` treats a branch guarded by `url_has_allowed_host_and_scheme(value, ...)` as checked, also through an alias of the function and with the `url` keyword argument. It also trusts a nested guard, a conjoined guard, and a guard of the form `(x or y) and not guard(x)`, when the fallback is a fixed value. The Kotlin and Java path rules treat `System.getProperty("java.home")` like `user.home` and `java.io.tmpdir`. `ward:javascript/shell-option` and its TypeScript twin report the `shell` option only when its object reaches a `child_process` or `execa` call, directly or through a variable, and `insecure-random` no longer treats a plain `id` name as a secret.
- Rust: a file that its parent declares as `#[cfg(test)] mod x;` is test code, also with `#[path = "x_tests.rs"]`, so rules that skip tests, such as `wildcard-imports`, report nothing in it (#922).
- Flow-typed JavaScript is analysed (#953). A `.js` file with Flow syntax, marked `@flow` or not, is parsed by blanking its type syntax, and the gate summary counts the files left without analysis. The parser reads `import type`, annotations, `as` casts, `extends` bounds, `declare` forms, `opaque type`, `component` and `hook` declarations and types, `match`, conditional types, inline interfaces, type guards, enums, `{type X}` in a value import, a parenthesized function type as the return type of an arrow, JSX text that starts with a parenthesis, and a method with a computed key and a return type. On a large Flow project every file is now analysed: a re-check found none left without analysis. `ward:javascript/no-self-assign` no longer reports a Flow cast such as `x = x as T` (#1001).
- JavaScript and TypeScript parsers (#952, #955, #928, #964, #998, #999): a trailing comma in a JavaScript parameter list parses (#952); `using` declarations and `import x = require()` parse, and a body that the control flow cannot lower is a warning, not an `EXECUTION_ERROR` (#955); a bare generic call such as `get<T>()` and a comment in a closing tag parse in `.tsx` (#928); an arrow function with a block body before an object literal parses (#964); `export = x` parses as an export, and `no-undef` reports neither it nor an import-equals name (#998); negative literal types and body-less declarations without a semicolon parse (#999).
- JavaScript and TypeScript rules (#964, #965, #966, #984, #986): `no-unused-function-parameters` counts a parameter read in the `if` of an arrow function (#964); `no-undef` knows the subject of a type predicate and the globals that the project declares (#965); `no-dupe-class-members` and `no-unused-private-class-members` ignore overload signatures, `this.#x++` used as a value counts as a read, and `no-use-before-define` reports a hoisted function only with the option `functions = true` (#966); `no-global-dirname-filename` reports only the `__dirname` and `__filename` that an ES module leaves unresolved (#984); and `no-misused-promises` accepts a null check on a union that includes `null` or `undefined` (#986).
- Swift: the parser reads key paths to nested tuple elements such as `\.0.1` and tuple root types, and keeps `0.1` as one number (#929).
- Kotlin: the parser accepts `else` guards in `when`, annotations before a context property, context function types, a function type as a supertype, type arguments split over lines, and multi-dollar strings, where only the full run of dollars starts an interpolation (#954). `has-platform-type` reports nothing in a non-JVM source set or for a member of an anonymous object, `redundant-suspend-modifier` skips interface members and reads of `coroutineContext`, `unnecessary-safe-call` no longer gives a name the nullness of the expression around it, so it stays quiet inside string templates, and the iterator delegation of `iterator-not-throwing-no-such-element-exception` is read (#968). `implicit-default-locale` matches the declaring type and `suspend-fun-with-flow-return-type` the return type, not a text pattern (#958, #961).
- Python: `modified-iterating-list`, `-dict` and `-set`, `strip-with-multi-characters`, `unexpected-special-method-signature` and `self-cls-assignment` read the syntax tree instead of text, so substring names, unclosed literals and parameter counts no longer mislead them (#960). The scope rules `redefined-while-unused`, `method-hidden`, `no-value-for-parameter`, `self-assigning-variable` and `undefined-export` exempt `@overload` stubs, property setters, `X = X` in a class body, a module `__getattr__` and shadowing locals (#967). A dotted class pattern in `match` no longer makes the module look possibly unassigned: its names are read, not bound (#997). `hardcoded-password-string` and `hardcoded-password-default` judge the value, not a list of names, and skip a value that repeats the keyword of the name (#958).
- Java parser: a method reference through `Interface.super::method` or `Outer.super::method` parses (#977).
- Java false positives (#940, #944, #945, #946, #947, #958, #961, #970, #979, #981, #995): `static-or-default-interface-method` reports only in files that import an Android type (#940); `infinite-recursion` and `il-infinite-recursive-loop` skip a call to a varargs overload of the same name (#944); `re-bad-syntax-for-regular-expression` judges only a complete string literal, not a concatenation (#945); `dmi-arguments-wrong-order` is a type-aware rule for `java.util.Objects` and Guava `Preconditions`, so a method of another type with the same name is not reported (#946); `null-ternary` reports the conditional only when it is the whole initializer, not an argument of a call, and reads a condition with calls nested three levels deep (#947); `provides-method-outside-of-module`, `cookie-missing-secure`, `unnecessary-check-not-null` and `check-not-null-multiple-times` match the declaring type (#958); `dep-ann` and `missing-deprecated` match `@Deprecated` with arguments (#961); identity checks on threads and standard streams, regions held with `lock()`, `@Override` methods of anonymous classes and instance lazy fields are no longer reported by the concurrency rules (#970); `isc-instantiate-static-class` reports an instantiated static-only class even when it is annotated, and the rules for `readObject`, `List.remove(int)`, `String[]` locks, a chained `getConnection`, shadowing locals and emptiness helpers read the symbol, signature or type instead of a name or text shape (#979); `empty-if`, `dead-exception`, `rv-exception-not-thrown` and the two size comparison rules match on the syntax tree and the receiver type, so an exception returned from a `switch` arm and the `size()` of a type that is not a collection are handled (#981); and `public-member-in-non-public-type` exempts an overriding generic method (#995).
- Java findings that were missed (#937, #978): `dm-default-encoding` and `reliance-on-default-charset` report `new String(byte[])`, limited to an argument named like bytes or produced by a byte-producing call (#937); `suspicious-equals-method-name` and `override-both-equals-and-hashcode` read the parameter from its type node, so `equals(@Nullable Object)` is recognised (#978).

### Internal

- The Java parity tools follow the pinned upstream lists and move to PMD 7.30 and the current tool versions (#925), the dotnet parity test pins the analyzer versions of the catalog lists (#926), the Java parity tools are resolved with the pinned dependency plugin and cached, and the Java matrix saves its Gradle cache on release branches (#931).
- This repository's `ward.toml` enables the `dependency-trust` check in the `ci` profile (#927), and the `ward` and `crap` gate findings of the repository's own modules are fixed (#931).

## [0.12.3] - 2026-11-29

Single-gate runs with `ward check --gate`, a configurable number of listed findings, a `dependency-trust` check for unknown packages and brand-new versions, and an `agent` preset for code that coding agents write; plus the false positives, missed findings, parser gaps and new rules found by comparing Ward with the reference tools of each language on real projects (#796), a file that does not parse reported as one finding instead of failing the gate, and Swift and Rust analysis that finishes on large projects.

### Added

- `ward check --gate <name>[,...]` runs only the named `[checks.<name>]` of `ward.toml`, without profiles, for example `ward check --gate vulnerabilities` or `ward check --gate ward --path src/Foo.java` (#791). The option may be repeated or comma-separated, the gates run in `ward.toml` order, a check with `enabled = false` still runs when named, and an unknown name is an error that lists the available checks. It cannot be combined with `--profile`. In a Turborepo root the name must exist in the root `ward.toml`; a member that does not define it is skipped.
- `ward check --max-findings <n>` and the top-level `max-findings` key of `ward.toml` set how many findings each gate lists, in every format (#870). The default stays 50, `0` lists all (for example for a SARIF upload), and a negative or non-integer value is rejected. The full count stays in the summary and in `findingsTotal`.
- The native `dependency-trust` check (#794) fails on a declared dependency that its registry does not know (`ward:deps/unknown-package`: a name an agent invented, which anyone can register later) and on a resolved version, direct or transitive, published fewer than `minimum-age-days` days ago (`ward:deps/minimum-release-age`, default 2, `0` turns it off). It checks npm (npm, pnpm, Yarn, Bun) against `registry.npmjs.org` and PyPI (uv, Poetry, pip) against `pypi.org`; Maven, Gradle, SwiftPM, Cargo and .NET are listed as not checked and do not fail. It sends the package names to the public registry, so private names go in `internal` (an exact name or a prefix such as `@company/*`); offline, with `--offline` or when a registry cannot be reached, it reports that it could not verify and does not fail. Git, URL and path dependencies are not checked. `ward init --gate dependency-trust` writes it in the `pre-push` and `ci` profiles.
- The `agent` preset, `ward init --preset agent` (option only, not in the wizard), for projects whose code is mostly written by coding agents (#795). It selects the rules of `strict` in the `security`, `secrets`, `correctness`, `null-safety`, `error-handling` and `concurrency` categories and of `standard` in every other category, the coverage and mutation minimums of `strict` (85% line, 75% branch, 60% mutation), the dependency gates of `strict` plus `vulnerabilities`, `license` and `dependency-trust`, and the same `edit` profile as the other presets. It adds no rule or option; `ward rules list --preset agent` and `[select] preset = "agent"` work too. It supports Java, Kotlin, TypeScript, JavaScript, Python and Swift; on a Cargo or .NET project init refuses it and writes nothing. It needs the network for the dependency gates.
- New Java rules (#808, #813): `control-flow-in-test` (an `if`, loop or `switch` in a test method), `array-record-component`, `string-splitter` (`split` without a limit), `future-return-value-ignored`, `invalid-inline-tag` and `inherit-doc` (`{@inheritDoc}` with nothing to inherit), all in `strict`, and `invalid-param` (a `@param` that names no parameter), in no preset because `javadoc-method` already reports the same tag.
- New Kotlin rules (#827–#835): `nesting-depth` (more than 3 levels), `illegal-catch` (a catch of a generic exception type), `line-length` (120 characters) and `unused-imports` in `standard` and `strict`; `undocumented-public-property`, `missing-javadoc-method`, `return-count` (more than 2), `labeled-expression` and `string-literal-duplication` in `strict`.
- New Swift rules in `strict` (#891–#900): `type-contents-order`, `explicit-type-interface`, `missing-docs`, `anonymous-argument-in-multiline-closure`, `explicit-acl`, `let-var-whitespace`, `sorted-enum-cases`, `implicit-return`, `switch-case-on-newline` and `no-magic-numbers`. Known limit: `type-contents-order` does not look inside `#if` blocks.
- New Python rules in `strict`: `unused-unpacked-variable` for names that tuple unpacking binds and nothing reads (#864), and the security rule `sql-built-from-parameter` for SQL text built from a function parameter with an f-string, concatenation, `%` or `format` and passed to a DB-API `execute`, without needing an HTTP source (#867, CWE-89).
- The C# rule `record-parameter-name-pascal-case` (`standard`, `strict`) reports a lowercase positional record parameter (#874).

### Changed

- **A file with a syntax error is reported as one `syntax` finding instead of failing the whole `ward` gate** (#842). The finding names the file and the position of the first error, the gate fails, and every other file is still analysed and reported; before, one unparsable file turned the gate into an execution error that printed no findings. This applies to every language.
- **C# rules honour `#pragma warning disable` and `restore`** for the analyzer ids they follow in the rule catalog (`field-not-private` follows `SA1401`, for example) (#878). Ids are matched one by one, and as in the compiler a bare `#pragma warning disable` hides every C# rule until a bare `restore`. A pragma for an id that no Ward rule follows has no effect.
- **Rust rules honour `#[allow(...)]`, `#[expect(...)]` and `#![allow(...)]`** for the lint of the same name, on the item, module or file, and `unwrap-used`, `expect-used`, `panic`, `dbg-macro`, `print-stdout`, `print-stderr` and `indexing-slicing` report nothing in test code (`#[cfg(test)]`, `#[test]`, files under `tests/`) (#901). The engine reads these language-owned suppressions through a new `FindingSuppression` port; no other suppression comment is read.
- C# analysis skips generated files: a file with an `<auto-generated>` header and `*.Designer.cs`, `*.g.cs` and `*.g.i.cs` (#872).
- Rules that now report more on existing code: `ward:java/guard-log-statement` reports unguarded concatenated log calls at `info`, `warn` and `error` too (#812); `ward:java/final-local-variable` reports enhanced-`for` variables and locals assigned once after their declaration (#805); `ward:java/too-many-methods` counts interface methods and `data-class` counts accessors of any visibility, as PMD does (#820); `ward:java/missing-javadoc-type` covers member types of interfaces and annotations (#809); and the four new Kotlin `standard` rules above apply to `standard` projects.
- `ward:java/multiple-string-literals` reports a repeated literal once, at its first occurrence, when it appears more than three times, instead of every occurrence from the second (#801).

### Fixed

- Swift and Rust analysis finishes on projects of about 2,000 files (#880, #919). The prediction caches that every ANTLR parser shares grew without bound until the JVM spent its time collecting garbage; they are now emptied when a grammar holds more than 50,000 states, which never changes a parse tree (#880). A Swift test class with many generic properties took parse time that grew with their number (1.7 s for 35, 20.5 s for 280); a quick prediction now decides those cases in under 0.3 s (#880). The Rust lexer no longer runs every rule again for each token (95 s to 0.2 s on the ripgrep and tokio corpus), and a quick prediction decides where statements and blocks end (parsing 47 s to 6 s), with the same trees (#919).
- The Rust parser ends a block-like statement (`if`, `match`, `loop`, a block) before a next statement that starts with an operator (`*x = v`, `-1`, `&f`, a tuple), as rustc does, instead of reading both as one expression; blocks nested in a statement are lowered as control flow, which removes the `ward:rust/unused-assignments` false positives after a let-chain or across loop iterations (#905). A cast followed by `<` now opens generic arguments.
- `duplicate-code` tokenizes files in parallel and reports the progress of the stage, so it no longer runs single-threaded and silent on large projects (#868).
- Java false positives (#804, #806, #807, #810, #811, #816, #817, #818, #819): `avoid-nested-blocks` reports only bare blocks, not `try` or `synchronized` bodies; `field-no-init` accepts fields assigned in `@BeforeEach`, `@BeforeAll` and the other test lifecycle methods; `method-no-init` skips the empty no-argument constructor of a JPA entity; `nested-if-depth` counts an `else if` chain as one level; `illegal-token` no longer reads a method reference as a label; `sbsc-use-stringbuffer-concatenation` skips numeric `+=`; `magic-number` ignores annotation element defaults; `avoid-using-hard-coded-ip` validates IPv4 octets and recognises IPv6 addresses such as `::1`; the own-member report of `unnecessary-fully-qualified-name` has its own message and skips shadowed names.
- Java findings that were missed (#802, #803, #807, #815): `pass-nullable` resolves a callee declared in another class; `rv-return-value-ignored-no-side-effect` reports a discarded record accessor or getter result; `unnecessary-fully-qualified-name` reports a member read through the name of its own enclosing type; `unused-import` reports an import used only in a qualified name or a comment. Tests now pin that `vulnerabilities` scans a transitive Maven dependency whose version `dependencyManagement` sets, which it already did (#814).
- Kotlin (#821–#826, #836–#841): the parser accepts explicit backing fields, `fun interface`, bound references, context parameters on properties and a trailing comma after lambda parameters or before a trailing lambda (#826, #837). `magic-number` skips literal receivers and named arguments and reports annotation arguments (#821); `property-name` accepts overrides, `_backing` properties and private top-level capitalized names (#822); `function-name` skips `override` functions (#823); `may-be-const` reports only compile-time constants, not `96.dp` or `26..35` (#824); the value before `::` counts as a read in `unused-local-variable` (#825). Missed findings: `not-implemented-declaration` reports `throw NotImplementedError(...)` (#836), `throwing-exceptions-without-message-or-cause` reports every argument-less construction of a listed exception (#837), a data class that implements `Serializable` without `serialVersionUID` is reported (#838), an unused private `@Composable` or top-level private function is reported (#839), and an `it` parameter after another parameter is reported (#840). detekt `CognitiveComplexMethod` stays a separate planned row (#841).
- TypeScript and JavaScript (#843–#858): the parser accepts function types in a conditional `extends`, empty tuple types, indexed-access index keys, generic function expressions in `.tsx`, comments between JSX attributes, type arguments on JSX elements and leading operators in type predicates (#843), and never reads `case` or `default` as the start of an expression, so a later `case IDENT:` is no longer a label with six false findings (#844). False positives are fixed in `no-undef` for DOM and ES lib type names (#845), `no-useless-lone-block-statements` for `case` bodies (#846), `no-unused-function-parameters` for constructor parameter properties (#847), `prefer-const` and `unused-assignment` for array-destructuring targets (#848), `unused-local-variable` for a local named `module` (#850), `require-await` for an empty async function (#851), `no-unused-template-literal` for a template with quotes (#852), `consistent-type-imports` for `import type * as X` (#853), `array-callback-return` for an async callback (#854), `no-redeclare` for overload signatures (#855), `server-side-request-forgery` for browser code (#856), and `prototype-pollution` for a constant object literal assigned to `__proto__`; it now reports a request-controlled key instead (#857). `no-useless-catch-binding` reports unread catch bindings, as its row said (#849), and ESLint `one-var` is its own planned row (#858).
- Python (#859–#866, #869): `use-implicit-booleaness-not-comparison` reports only an operand known to be a list, dict, set, tuple or str (#859); `missing-function-docstring` skips nested functions and overriding methods (#860); `undefined-name` binds PEP 695 type parameters, `type` aliases and `match` captures and skips comprehension variables in f-strings (#861); `no-value-for-parameter` no longer resolves a call through a parameter (a pytest fixture) to the module function of the same name (#862); `arguments-differ` and the docstring rules compare with base classes imported from other modules (#863); `hashlib-insecure-hash-function` reports calls inside f-string fields (#865); `hardcoded-password-string` reports only a whole string literal (#866). Ruff D101–D103, SIM201/SIM202 and Pylint `invalid-name` map to the rows that report them (#869).
- C# (#871, #873–#877, #879): `field-not-private` skips `static readonly` and struct fields (#871); `constant-on-left-of-comparison` no longer reads `<<` as a comparison (#873); member naming follows StyleCop `SA1300`, allowing `_` prefixes and accented letters (#874); `one-class-per-file` counts records, structs, interfaces and enums (#875); `visible-instance-field`, `identifier-underscore` and `mutable-static-field-visible` follow effective visibility, report `protected` fields and check enum members, and interface members without a modifier count as public (#876, #877). The pinned .NET analyzer lists are refreshed (analyzers 11.0.100, code style 5.9.0, StyleCop 1.3.180) and `CA5359` maps to `tls-verification-disabled` (#879).
- Swift (#881–#890): the parser accepts operators that start with a dot, attributes with generic arguments or a module qualifier, trailing commas in every list (Swift 6.1), `#unavailable`, imports with an access level, key paths through a tuple index, any `swift(...)` condition, `where` after the inheritance clause of a protocol, `(+)` as an expression and `??` inside a conditional (#881). `inclusive-language` no longer reports `mastercard` (#882), `function-name-whitespace` accepts operator declarations (#883), `compiler-protocol-init` reports only a literal argument (#884), `identifier-name` skips enum-case references in patterns (#885) and now checks parameters, pattern bindings and closure parameters and rejects underscores (#886), `private-unit-test` reports only parameterless test methods (#887), `static-operator` reports global operator functions with modifiers or attributes (#888), `strict-fileprivate` reports `fileprivate` types and `fileprivate(set)` (#889), and `closure-parameter-position` reports parameters on a later line than the brace (#890).
- Rust (#902–#918): the parser accepts expression attribute values such as `#![doc = include_str!(...)]` and range patterns with path or open bounds (#902), a `;` after a multi-line brace-delimited macro (#907), and parses the arguments of std macros as expressions so call rules see them (#910). False positives are fixed in `redundant-closure`, `len-zero`, `map-clone` and `manual-string-new`, which report only where the source states the type (#903); `wildcard-imports`, which skips `pub use` re-exports and test code and reports nested globs (#904); `redundant-static-lifetimes` for associated consts (#906); `too-many-lines`, which counts only body code lines (#908); `manual-range-contains`, which needs literal or constant bounds (#911); `zero-prefixed-literal` for all-zero literals (#912); `write-with-newline` and `print-with-newline` for `\r\n` (#913); and `non-camel-case-types` for `V1_1` (#914). Missed findings: `unreadable-literal` reports floats, exponents, suffixed and radix literals (#909), `needless-bool` more forms (#915), `unreachable-code` the code after a diverging call (#916), and `useless-format` a literal with escaped braces or a raw string (#917). The pinned Clippy and rustc lists are refreshed to 0.1.100 and 1.100.1 (#918).

## [0.12.2] - 2026-11-28

Fewer taint false positives in Node and Java, `@NullMarked` packages and JDK nullable returns in the Java null-safety rules, a `secrets` history scan that no longer stops on large batches, and a cold `ward` gate back to the speed of 0.12.0.

### Fixed

- The cold `ward` gate is back to the speed of 0.12.0 (#798). In 0.12.1 the taint summaries of every method in a file's dependency closure were computed again for each file, serially, so a cold run on a large repository did not finish in hours. The analysis of a method is now shared between the files that reach it with the same matching specification entries, the facts of each graph are read once per run, a summary round reuses the result of a method that no changed summary names, and the cache keys of the units are computed on the analysis threads. Findings are unchanged; on Ward's own repository a cold gate measured 798 s, against 823 s for 0.12.0.
- The `secrets` history scan (`scan-history = true`) no longer fails with "the history from commit … is larger than the batch limit" (#790). A batch of 200 commits over 64 MiB is halved and read again from the same position, down to one commit; a single commit that is still over the limit is read file by file, and a file that cannot be read is skipped with a warning that names the commit, never its content. Every other commit is scanned.
- The Java `null-safety` rules honor `@NullMarked` on a package (#792): `method-no-init`, `return-nullable`, `pass-nullable` and `assign-field-nullable` fire for every class of a package whose `package-info.java` carries `@NullMarked`, as with the class annotation, and a `@NullUnmarked` class or nested class inside a marked package or class stays unmarked. The null-safety rules now have capability `TYPES`, which reads the package annotation from the project's sources.
- `ward:java/dereference-nullable` knows the JDK methods that may return null (#793): `Map.get`, `put`, `remove`, `putIfAbsent`, `Map.getOrDefault` and `getProperty` with a null default, `System.getProperty`, `System.getenv(String)`, `Class.getResource`, `Throwable.getMessage`, `Reference.get`, `Queue.poll` and `peek`, `BufferedReader.readLine`, `Path.getParent` and others, written from the Javadoc as a table. A call is reported when its receiver is declared in the file; a `containsKey` check or a null check of the same call in the method keeps it quiet.
- The Node taint rules treat the rows that an ORM reads (Sequelize `findByPk`, `findOne`, `findAll`; TypeORM `findOneBy`, `findBy` and the other repository reads; Prisma `findUnique`, `findFirst`, `findMany`) as stored data that users wrote, with `possible` confidence, so default `strict` stays quiet and `min-confidence = "possible"` shows them. A taint specification source may now carry `assumed = "<reason>"` to make its flows `possible`. A method of an exported object (`security.authenticatedUsers.get(token)`) is named `module#object#method` and `ns.object.method()` is followed across a relative import, so a keyed read does not carry the key's taint: the Juice Shop false positives `profileImageUrlUpload.ts:29` and `profileImageFileUpload.ts:42` are gone (#748), and the five `routes/userProfile.ts` true positives stay, through the stored user (#786). `file-type`'s `fromBuffer` is a path sanitizer. The Juice Shop benchmark now runs with `min-confidence = "possible"`.
- `ward:typescript/path-traversal` and `ward:javascript/path-traversal` treat a key as a name of the program past a null check of the lookup that vouched for it (#748): a function that returns `null` unless `if (known.has(key))` holds, where `known` comes from `await getter()`, vouches for the `key` of a caller that exits on `x == null` or `!x` after `x = await f(key)`. The collection must be one that only its file writes to (a top-level `let` or `const` that starts as `null` or an empty `new Map()` or `new Set()`, and is only read, compared with `null`, reset, written with `set`, or returned by the getter), every call of the getter in the project and its dependents must keep the result in a local that is only read or written with `set`, and no key of such a `set` may carry taint. A map written with request data, a check whose null branch does not exit, a lookup with another return, and a collection handed to another function still report. `vulnCodeSnippet.ts:89` and `:90` of Juice Shop leave the list; `vulnCodeFixes.ts:83` stays.
- `ward:typescript/dom-xss`, `ward:javascript/dom-xss` and `unsafe-framework-trust` no longer report a value that only holds data the program wrote (#749, #788). A parameter of a function that is not exported counts as such data when the file calls it only by name and every call passes it: a string constant, an element of a constant array or object of constants, in the file or in a file it imports, or the output of `snarkdown(...)` over such data (the default export of the `snarkdown` package turns a Markdown string into an HTML string and reads nothing else). An array or object counts only when no code of the two files can change it: assigning to a member, calling a method that is not an element accessor, or sending it where the analysis does not follow it keeps the finding, as do an exported function, a function passed as a value, and one call that passes request data. These four rules now read the files their file imports, so a cached result of a Node taint rule is keyed on the text of those files instead of on a taint summary. Known limit: a file that imports an exported constant and is not among the files the sink's file depends on can still change it unseen.
- `ward:typescript/path-traversal` and `ward:javascript/path-traversal` treat a key as a name without a path separator past a check of a cached listing (#797): a function with one parameter `key` that returns only `cache[key]`, where `cache` is a top-level empty object that only that function mentions and writes `cache[key] = { list }`, with `list` a local array that only `list.push(...)` inside `if (entry.startsWith(`${key}...`))` fills, in `for (const entry of entries)` over `const entries = readdirSync(...)`. A caller that exits on `x.list.length === 0` (or `!x.list.length`) or reads `x` in the `else` branch of it vouches for its `key`. A cache that another place writes or exposes, a list that grows outside the prefix test, a listing without the prefix test, and a caller whose empty branch does not exit still report. `vulnCodeFixes.ts:83` of Juice Shop leaves the report.
- `java.np-parameter-must-be-nonnull-but-marked-as-nullable` no longer reports a parameter whose type argument (`Map<String, @Nullable Object>`), array component or qualified inner type carries `@Nullable` (#789); only an annotation on the parameter's own top-level type counts.

## [0.12.1] - 2026-11-25

The `strict` preset reports fewer false positives in every language (#726): each one found by the pinned corpora is now a passing fixture or is listed with an issue, taint findings carry a confidence, and the differential corpus covers Python, TypeScript/JavaScript and Swift.

### Added

- The differential corpus covers Python, TypeScript/JavaScript and Swift (#760): the full-stack FastAPI template, NestJS and Vapor are pinned in `corpus/archives.txt`, measured with the `strict` preset by three new corpus smoke tests, and `diff-findings.sh` and the `corpus-diff` job accept `python`, `node` and `swift`. The three false-positive causes and ten parser gaps it found are open as issues and listed in the corpus files.

### Changed

- **Taint findings have a confidence, and every taint rule reports only `proven` flows by default** (#762). A flow is `possible` when it crosses a step the analysis assumed: a call into project code that it does not follow (an overload, a call through an interface with several implementors, a receiver whose type is not known) or a field that one method writes and another reads. A proven flow to the same place always wins, so no fully resolved flow is hidden, and a function whose own flow is `possible` passes that on to its callers. The rule option `min-confidence = "possible"` reports the `possible` flows too. `ward check --format json` writes `confidence` and, for a possible flow, `assumptions` on each taint finding, and SARIF writes them in the result `properties`. Over the pinned corpora (Java, Kotlin, Healthchecks, CTFd, got, Juice Shop, Swift) no finding turns `possible`, so no labelled true positive is hidden; the C# holder object passed to `Process.Start` stays proven, as a container that a sink receives does hold the value.

### Fixed

- `ward:swift/duplicated-key-in-dictionary-literal` no longer reports a literal that initializes a binding annotated with a named type other than `Dictionary`, such as `let headers: HTTPHeaders = [...]`, which keeps repeated keys (#784, in part: a literal passed as an argument is still reported).
- `ward:python/hashlib-insecure-hash-function` follows where an MD5 or SHA-1 digest goes (#732), instead of reporting every call. A digest that only names a file or a path (`os.path.join`, `open`, the stem of a file name) or keys a mapping is not reported. A digest that is compared, given to `hmac` or `compare_digest`, returned from a function that no call of the file takes, or used for nothing is reported as before. A digest that goes where the analysis does not follow it (stored in a field or an item, passed to another call, returned to callers that only store it, as `hash_file` of CTFd) is a `possible` finding, shown with `min-confidence = "possible"`; the callers in other files are not seen. A call with `usedforsecurity=False` is still skipped.
- The taint rules for TypeScript and JavaScript follow a call through an import of another file: a function that a file exports is named `module#name`, and `import { f } from '../lib/files'`, `import * as files from '../lib/files'` and `require` reach it, so the summary of the callee applies. A callee that returns a constant is no longer a path, and the request query that reaches `logger.warn` inside `findChallengeByName` of Juice Shop is a new true positive (`ward:typescript/log-forging`). The rules of the `ward-lang-node` taint family have the `TAINT` capability, so their findings follow the files they depend on.
- A function that returns an operand of a conditional or logical operator (`return str.length > n ? str.substr(0, n) : str`) returns the taint of that operand: the callee summary lost it, so such a helper looked clean once its call was resolved (`utils.trunc` of Juice Shop).
- `ward:typescript/path-traversal` and `ward:javascript/path-traversal` read `obj[key]`, and `map.get(key)` on a `Map` that the function declared, as a member of the object: the key adds nothing to the value. A parameter, and a tainted object or map, still report. The `profileImage*` and `vulnCode*` lines of Juice Shop stay listed (#748), as `hacking-instructor/index.ts:126` does (#749): they need an object-literal method (`authenticatedUsers.get`), a proof that a function answers 404 unless a key is a member of a set it reads from disk, or an exported constant table of another file.
- `ward:python/code-injection` no longer reports a method named `exec` or `eval` (SQLModel and SQLAlchemy `session.exec(statement)`): only the builtins, written bare or as `builtins.exec`, are sinks (#781).
- `ward:typescript/prototype-pollution` and `ward:javascript/prototype-pollution` no longer report a string, template or regular-expression literal that begins with `__proto__=`; property writes still report (#782).
- `ward:swift/weak-random` no longer reports the declaration of a function named `random` or `rand`, nor a call of a function that the same file declares; a call of the C library generator still reports (#783).
- `ward:typescript/xss` and `ward:javascript/xss` no longer report a value written to a response that is typed `text/plain` and sends `X-Content-Type-Options: nosniff`, set in the body or by a helper that sets both on the response it is given; HTML, a type that is not a literal, a type changed or a header removed afterwards, a response without `nosniff`, and headers set on another response still report (#785).
- The TypeScript and JavaScript parser accepts the constructs that left 82 files of the NestJS differential corpus unanalysed: a trailing comma in a type parameter list, type predicates (`x is T`, `asserts x is T`, `this is T`, `module is T`) in class and interface member signatures, `import('module')` types including `typeof import('module')`, type arguments on decorators, an optional generic method (`name?<T>()`), several decorators on one constructor parameter, and decorators before `export class` in JavaScript (#771, #772, #773, #774, #775).
- The Swift parser reads `mutating` and `nonmutating` accessors and `} set {` on one line, `async` as a name, enum cases with labelled associated values (`case host(_ host: String?, port: Int?)`), raw strings that hold quotes, `\u{…}` escapes of any length, `[Key: Any]()` calls, `[...]` subscripts, `value?[...]` and `;` between members, so the 25 Vapor files it rejected are analysed (#776, #777, #778, #779, #780); `implicit-getter` no longer reports a `get` next to a `nonmutating set`.
- The Kotlin taint rules follow a request value through a layered service: a call through a constructor property (`class Controller(private val service: Service)`) reaches the method of `Service`; `import org.springframework.web.bind.annotation.*` finds `@RequestParam`, `@PathVariable` and `@RequestBody`; a `val` that holds `LoggerFactory.getLogger(...)`, `Logger.getLogger(...)`, `LogManager.getLogger(...)` or `LogFactory.getLog(...)` has the logger type, so `ward:kotlin/log-forging` reports it; an extension function of the same file is followed with its receiver as the first argument and `this`; `toInt()`, `toLongOrNull()` and the other string conversions clean the value (#760).
- `ward:kotlin/untrusted-redirect` reports `call.respondRedirect(url)` of Ktor and `ward:kotlin/server-side-request-forgery` the `get`, `post`, `request` and related calls of a Ktor `HttpClient` (#760).
- The Kotlin taint rules treat a value as clean past `if (x !in ALLOWED) throw ...`, `if (!ALLOWED.contains(x)) return`, `require(x in ALLOWED)` and `check(ALLOWED.contains(x))` when `ALLOWED` is a `val` of the file that holds `setOf` or `listOf`, also when the check is made in a method that the caller calls, as for Java (#759).
- The Kotlin parser accepts the range-until operator `..<` and a bound callable reference on a class literal (`value::class::simpleName`); the two files of ktor-samples that it rejected are analysed (#767; the underscore float literal named in the issue was not the cause).
- `ward:typescript/path-traversal` and `ward:javascript/path-traversal` treat a name as clean inside `if (LIST.includes(x))` and past `if (!LIST.includes(x))` when that branch exits, in `const v = LIST.includes(x) ? x : 'default'` and, for a function that throws unless its parameter is on the list, after a call to it (`LIST` is a literal array or a constant table of the file; `.has` works too). A list built at run time, a ternary that gives another value, a guard that does not exit and a function that only returns early still report (#748; the `profileImage*`, `vulnCode*` lines stay listed: they need the lookup in another function or file).
- The taint analysis of TypeScript and JavaScript follows a value that a conditional or logical operator picks (`const v = req.query.a || 'x'`, `c ? a : b`, `x = a ?? x`): it was lost before, so these flows were not reported; a condition alone does not taint the value. Juice Shop shows seven more true positives (`search`, `trackOrder`, `showProductReviews` and four wrong coding-challenge fixes).
- A function whose parameter check leaves it clean now vouches for the argument of its callers in TypeScript and JavaScript too: the call span of those calls is only the name, and the clean write used to land before the call.
- `ward:typescript/xss` and `ward:javascript/xss` no longer report `res.end(JSON.stringify(x))` or `res.write(...)` when the same response was given a JSON content type before the write on every path of the handler (`setHeader`/`header`/`set`/`append` of `Content-Type`, `type`, `writeHead`), and only when the `JSON.stringify` call is the whole argument; without a content type, with `text/html`, with a type set on another response or only under a condition, the write is still reported (#757). A taint sink may list `except-calls` for this.
- `ward:typescript/path-traversal` and `ward:javascript/path-traversal` treat a path that was resolved with `path.resolve`, `normalize`, `join` or `realpath` as clean inside `if (p.startsWith(base))` and past an `if` that exits when `!p.startsWith(base)` holds, and a value read from a table of constants (`TABLE[key]`, `TABLE.get(key)`) as the program's own (#748; only the `server.ts` guard is fixed, the other five lines stay listed).
- `ward:typescript/dom-xss`, `unsafe-framework-trust` and `cleartext-transport` (and the JavaScript rules) now read the value they report through the data flow of the function: a value built from constants, arithmetic, comparisons, `Number(...)`, `.toFixed(...)` and `.length` holds no markup, and a request whose host is the `address` that a server reports for itself stays on the machine (#750, #758).
- The taint analysis follows an arrow function whose body is one expression (`const pageOf = (url) => Number(url) || 1`) like a function with a `return`, so a sanitizer inside it is seen at the call (#742).
- `ward:swift/final-test-case` no longer reports a test case class that another class of the project inherits from, since a base class cannot be final (#755).
- `ward:python/path-injection` and `ward:python/template-injection` treat a name as clean inside `if name in names:` and past `if name not in names:` when that branch exits, only when `names` is a literal of constants, a name bound once to one, or the listing of a directory (#734; the `send_file(output)` lines stay listed).
- `ward:python/unused-function`, `unused-class`, `unused-method` and `unused-property` count the words of `*.html`, `*.jinja`, `*.jinja2`, `*.j2` and `*.txt` files as used names, so members that only a template reads are not reported (#728, #729).
- The Python unused-definition rules count `upgrade`/`downgrade` (alembic), the `handle_*` callbacks of `HTMLParser` and `_send`/`pipeline`/`close` of `StatsClientBase` as used (#729).
- `ward:java/log-forging` no longer reports `getRequestURI()`, the path as sent, which a servlet container does not accept with a raw line break; `getQueryString` and `getPathInfo` still report, also through `URLDecoder.decode`; `URLDecoder.decode` and `UriUtils.decode` of a direct `getRequestURI()` call report, since decoding can produce a line break; the decode of a constant or of a stripped value does not (#763, #770).
- The Java taint rules take the getters of a type that a `@RequestBody` or `@ModelAttribute` parameter binds as sources wherever the project reads them, also in another file and on an entity loaded again from storage (the generator-path shape of #769). That step is assumed, so such a flow is `possible` and shows only with `min-confidence = "possible"`; the entity that is the handler parameter itself stays `proven`. A call entry whose name ends with `*` matches a zero-argument call by prefix.
- `ward:java/header-splitting` no longer reports a header written from the `length` of an array or the `size()` of a collection; the array itself written to a header still reports (#764).
- `ward:java/path-injection`, `ward:java/regex-injection` and the other taint rules take `System.getProperty` of `user.dir`, `user.home`, `java.io.tmpdir`, `line.separator`, `file.separator`, `path.separator` or `os.name` with a constant key as trusted; a computed key or a custom property is still a source (#765).
- `ward:java/csrf-protection-disabled` skips a statement whose chain sets `sessionCreationPolicy(STATELESS)` and has no `formLogin`, `httpBasic` or `rememberMe` (#766).
- `ward:rust/get-first` reports only a receiver whose type is known to be a slice, array, `Vec` or `VecDeque`: a local is typed from the return type of a function or method of the file (through `?`, `unwrap` and `expect`, and `Self::Assoc` when an impl of the file fixes it) and from `for` and iterator-closure items of a known collection; a receiver of unknown type, such as a `Captures` returned by a trait method, is no longer reported, and the file-defines-`get` fallback is gone (#761).
- `ward:python/untrusted-redirect` no longer reports a request value that only follows a literal `?` in a concatenation or f-string, nor a call to a function of the file that returns only such a value; a value before the `?` is still reported. A new `query-part` sanitizer kind of the taint specification names those value parts (#733).
- `ward:python/path-injection` no longer reports a name assigned a member of a table that the program fixes with `TABLE.get(key)` or `TABLE[key]`, whatever the key is (a table of constants, or of the functions the file defines), and treats `io.BytesIO(...)` and `io.StringIO(...)` as buffers, not paths (#734).
- The Python taint rules follow a call into another module of the project: a function body is named by its module (`pkg.mod#name`), and a call of `from pkg.mod import f` or `m.f()` after `import pkg.mod as m` reaches it, so a value that `def dump_csv(name): return StringIO()` gives back is a buffer at the caller and no longer a path for `ward:python/path-injection` (#734). A function with `*args` or `**kwargs` is not followed, since its arguments cannot be matched by position.
- `ward:python/untrusted-redirect` no longer reports a value that a condition checked with a function of the project, in `if f(x):`, `if a and f(x):`, and past `if not f(x): <exit>` or `if a or not f(x): <exit>`, when the body of `f`, in any module, proves that the host of a value made from the argument is the host of the request or that it has no host: `if parsed.netloc: return False`, a `netloc` or `hostname` compared with `==` or `in` in the returned expression, or the result of another such function. A guard that does not exit, a function that can return true without the check, a value that the region assigns again and another value than the checked one still report (#733).
- `ward:python/sql-injection` treats an operand of a comparison as not being part of the SQL text, so `table.select().where(table.c.route == route)` is bound and not reported, which the calls of a function of another module would otherwise expose (#734).
- `ward:swift/async-without-await` no longer reports a function that witnesses an async requirement of a protocol declared in the project; it also skips one that witnesses an async requirement of an Apple SDK protocol its type conforms to (`URLSession*Delegate`, `AppIntent.perform()`, entity queries, `UNUserNotificationCenterDelegate`, WebKit delegates and others, listed in `async-requirements.txt`); the same method on a type that does not conform is still reported (#756).
- `ward:java/openjdk-annotation-location` accepts the layout `ward format` writes for a parameter or record component whose annotation spans lines, `) @B String x` (#700).
- `ward:java/left-curly` no longer reports the `{` of an annotation array that `ward format` moves to its own line (#705).
- `strict` no longer enables `ward:java/avoid-no-argument-super-constructor-call`, which contradicted `ward:java/call-super-in-constructor`; the pair is guarded by `PresetContractTest` (#701).
- A `[select]` that holds both rules of a contradicting pair (for example `java.array-trailing-comma` and `java.no-array-trailing-comma`) is now rejected with an error that names the pair, instead of reporting findings no code can fix (#711).
- C# text rules no longer read the code of an inactive `#if`, `#elif` or `#else` branch: it is blanked like a comment, so a match there is not reported (#708). No symbol is defined at the start of a file, as with `csc` without `/define`; the project's own symbols are not read.
- `ward init` no longer writes the `controller` / `repository` layer rule, or the matching starter rule of `ward-architecture.toml`, for Rust and C# projects, where it could never fire (#710).
- `ward:rust/len-zero` no longer reports `self.len() == 0` inside an `is_empty` method (#709).
- `ward:rust/wildcard-imports` leaves the glob of the variants of an enum, such as `use self::Kind::*`, to `enum-glob-use` (#709).
- `ward:rust/get-first` skips a file that defines its own `get` method, whose `get(0)` is not a slice access (#709).
- `ward:rust/non-camel-case-types` reads the name of an enum variant, not the attribute above it, and honours `#[allow(non_camel_case_types)]`; `non-snake-case` and `non-upper-case-globals` honour their `allow` too (#709).
- `ward:rust/non-snake-case` accepts raw identifiers such as `r#async` and constants used as match patterns (#709).
- `ward:rust/non-upper-case-globals` skips `const _` (#709).
- `ward:rust/single-component-path-imports` skips aliased imports such as `use serde_json as json;` and `pub use` re-exports (#709).
- `ward:rust/unused-import-braces` skips a braced import with a rename, `use a::{self as b};` (#709).
- `ward:rust/redundant-semicolons` skips the `;` after a statement that is a macro call with braces (#709).
- `ward:rust/needless-return` reports a `return` only when it is the last statement of the function (#709).
- `ward:rust/unreachable-code` knows that a `break` in the tokens of a macro such as `select!` ends a `loop` (#709).
- `ward:rust/unused-assignments` no longer reports a variable that a closure or async block names, or a name that starts with `_` (#709).
- `ward:rust/get-first` decides per call from the receiver's declared type: it reports `.get(0)` on a slice, array, `Vec` or `VecDeque` even in a file that defines its own `get`, and skips only a receiver of another type (#768).
- `ward:rust/unused-assignments` gives a closure or async block its own flow graph: a dead store of a variable the block declares is reported again, and only a variable the block reads from outside is a capture, not one it only writes or shadows (#768).
- `ward:rust/unreachable-code` honours `#[allow(unreachable_code)]` on the statement after an endless `loop`, which the own graph of a closure or async block now exposes (#768).
- `ward:rust/unused-variables` reads the names in the format string of any macro, raw strings and `macro_rules!` bodies, skips const generic parameters, and skips a constant or `let` under `#[cfg(..)]`, whose alternative may be the one used (#709).
- `ward:rust/unsafe-public-function` no longer reports `pub(crate)` functions, which are not public (#709).
- `ward:swift/unused-local-variable` no longer reports a name declared in each branch of an `#if` block and read after it (#752).
- `ward:swift/unused-parameter` counts the read of a parameter by `guard case .x(let name) = name` that binds the same name (#753).
- `ward:swift/weak-random` accepts `drand48` and `lrand48` when the same file seeds them with `srand48` and a constant or a seed parameter; a seed from the clock still reports (#754).
- `ward:java/duplicate-code` leaves `package` and `import` declarations out of the comparison, so two files that share only their imports are no longer reported as copies (#706).
- `ward:java/log-forging` takes the `replace` / `replaceAll` chain that removes `\r` and `\n` as a sanitizer on a receiver that is a call to `String.valueOf`, `String.format`, `String.join`, `Objects.toString` or `toString()`, and through a method of the project that returns the stripped value. A method that keeps one of the line breaks is still reported (#712).
- `ward:java/server-side-request-forgery` no longer reports a value that only fills the query or the fragment of a URL whose `http` or `https` scheme, host and `?` or `#` are in a constant prefix (`"https://host/p?x=" + v`, `String.format`, `formatted`). A value before the `?` or in the host is still reported (#759).
- `ward:java/server-side-request-forgery` follows an allow-list check into a method of the project: an argument that a method checks with `if (!ALLOWED.contains(v)) throw ...` is clean in the caller after the call, and a method that checks its parameter and returns an address built from it gives a clean value. A method whose check returns instead of throwing, or that can return before the check, does not count (#759).
- Taint analysis in every language treats a call to a method of the project as a clean value when no parameter reaches a value it returns and it passes none to a sink, so a helper that strips or checks its input is a sanitizer for its callers.

## [0.12.0] - 2026-11-22

Ward now checks Rust and C# projects (#642).

### Added

- `ward init` detects Cargo projects (#647) and .NET projects (#657), and sets up their gates, and finds `cargo`, `cargo-llvm-cov`, `cargo-mutants` and `dotnet` on the `PATH`.
- A Rust frontend (#648): a Rust grammar for editions 2021 and 2024 (`let`-`else`, let chains, async closures, C strings, raw borrows, `unsafe extern`), scope analysis that follows shadowing, imports, `if let` and match arms, and one control-flow graph per function with a body.
- A C# frontend (#658) written from the C# language specification, with preprocessor handling, scopes and control flow.
- `ward format` formats Rust (#649) and C#, matching the whitespace of `dotnet format` (#659).
- Rust rules mapped to Clippy and the rustc lints (#650): 92 `ward:rust/*` rules in the `standard` and `strict` presets. Every lint of Clippy 0.1.88 and rustc 1.88 is classified in the catalog as implemented, planned (#681–#683) or out of scope with a reason. `ClippyParitySmokeTest` compares the fixtures with the real Clippy.
- C# rules mapped to the .NET analyzers (CA), the Roslyn code-style rules (IDE) and StyleCop (#660), with planned rows in #677–#680, and a duplicate-code rule for C#.
- Dependency inventory, OSV vulnerabilities, licenses and SBOM for Cargo (#651) and NuGet (#661) projects, and the `build-policy` gate for `Cargo.toml` (#652) and NuGet package declarations (#662).
- Tests, coverage, mutation and architecture gates for Rust (`cargo llvm-cov`, `cargo-mutants`; #653) and C# (Cobertura, Stryker.NET; #663).
- The `api-compat` gate compares the public API of Rust crates (#654) and C# projects (#664).
- Taint analysis and security rules for Rust (command, SQL and path injection, disabled TLS verification, `unsafe` in public functions; #655) and seven `ward:csharp/*` security rules (#665).
- Rust and C# corpus smoke tests and compatibility matrices, with CI jobs `rust-matrix` and `csharp-matrix` (#656, #666).
- The Java corpus now measures the `strict` preset as well as the security rules, and adds Spring Data Examples as a modern corpus. A finding labelled as a false positive fails the test unless `java-corpus-approximations.txt` lists it with an open issue. `PresetContractTest` rejects contradictory or Android-only rules in a preset, and `UnknownTypeRulesTest` checks that a type rule reports nothing when the type is unknown (#698).

### Fixed

- `ward:java/header-splitting`, `ward:java/log-forging` and `ward:java/cross-site-scripting` treat a call on a `String` that returns a number or a boolean (`length`, `isEmpty`, `indexOf`, `equals`, ...) and `Math.max`, `Math.min` and `Math.abs` as sanitizers, since a number cannot carry a line break or markup (#704).
- `ward:java/cross-site-scripting` no longer reports a response body written with `getWriter()` or `getOutputStream()` in a method whose content types are all JSON; an HTML or non-literal content type is still reported (#704).
- The Java taint rules, such as `ward:java/server-side-request-forgery`, treat a variable as clean past `if (!ALLOWED.contains(value)) { ...; throw or return }` when `ALLOWED` is a `final` collection field with an initializer (#704).
- Fields that Lombok writes or reads, and classes it gives a constructor, are no longer reported by `field-no-init`, `np-unwritten-field`, `uwf-unwritten-field`, `uuf-unused-field` and `missing-static-method-in-non-instantiatable-class` (#713).
- `ward:java/replace-java-util-vector` reports `Vector` only when it is not imported from another package (#714).
- `ward:java/avoid-no-argument-super-constructor-call` skips a qualified `outer.super()` call (#715).
- `ward:java/unused-assignment` counts a read in a `finally` block as a read of the value assigned before the `try` (#716).
- `ward:java/dmi-collections-should-not-contain-themselves` reports only a receiver known to be a collection (#717).
- `ward:java/eq-other-no-object` skips a typed `equals` overload in a class that also declares `equals(Object)` (#718).
- `ward:java/eq-overriding-equals-not-symmetric` no longer judges a class whose nested superclass in the same file may define `equals` (#719).
- `ward:java/sing-singleton-has-nonprivate-constructor` reports only when the getter returns the shared instance (#720).
- `ward:java/unused-local-variable` no longer gives the reads of a local to a method with the same name (#721).
- `ward:java/uw-uncond-wait` no longer reports a static helper named `wait` (#722).
- `ward:java/mockito-usage` reports only calls on `org.mockito.Mockito`.
- The message of `ward:java/inner-type-last` names the inner type.

## [0.11.4] - 2026-11-20

### Fixed

- `ward:java/rv-return-value-ignored` and `ward:java/return-value-ignored` no longer report a call that is the value of a `case ... ->` rule in a `switch` used as an expression; an arrow rule of a `switch` statement is still reported (#702).
- `ward:java/log-forging` treats a chain of `String.replace` or `replaceAll` calls with literal arguments that removes both carriage returns and line feeds as a sanitizer of its receiver (#703).
- `ward:java/unsafe-deserialization-settings` reports `enableDefaultTyping` only with no argument, a `DefaultTyping` constant or `LaissezFaireSubTypeValidator`, not with a validator that lists the allowed types (#704).
- The message of `ward:java/csrf-protection-disabled` names `exclude-paths` in `ward-rules.toml` as the way to leave out an API that no browser calls with cookies, since Ward has no suppression comment (#704).

## [0.11.3] - 2026-11-20

### Fixed

- `ward:java/multiple-variable-declarations` no longer counts the pattern variables of a `switch` or record pattern as declarations (#690).
- `ward format` breaks an `extends`, `implements` or `permits` list after a comma, one continuation deeper, when the joined list does not fit the line width (#694).
- The `strict` preset no longer enables `ward:java/interface-member-implied-modifier` and `ward:java/class-member-implied-modifier`, which contradicted `ward:java/redundant-modifier` (#685). They stay in the catalog.
- The `strict` preset no longer enables `ward:java/no-array-trailing-comma`, which contradicted `ward:java/array-trailing-comma` and the layout of `ward format` (#695).
- `ward:java/static-or-default-interface-method`, an Android-only rule, no longer runs in `strict` on plain JVM projects (#686).
- `ward:java/array-is-stored-directly` no longer reports a parameter whose type only has an array as a type argument, such as `Provider<byte[]>` (#687).
- `ward:java/mf-class-masks-field` no longer reports `serialVersionUID` in a subclass of a JDK class such as `RuntimeException`: a package-private member is inherited only inside its own package (#688).
- `ward:java/loose-coupling` no longer reports the `extends` clause of a class that extends `ArrayList` or another implementation type (#689).
- `ward:java/reliance-on-default-charset` reports `getBytes()` only on `String`, not on any type with a method of that name (#691).
- `ward:java/uwf-unwritten-field` counts a write through another instance, as in a static factory, as a write of the field (#692).

## [0.11.2] - 2026-11-20

### Fixed

- `ward:java/openjdk-annotation-location` no longer reports a parameter list whose parameters start with annotations and sit on separate lines (#684). The rule now counts only annotation and modifier nodes, so the layout `ward format` writes passes.

## [0.11.1] - 2026-11-19

### Fixed

- `ward:java/package-case` no longer reports a lowercase package whose declaration carries an annotation, such as `@NullMarked` or `@Deprecated` in `package-info.java` (#674). The rule now reads only the qualified package name, and reports it at the name instead of at the start of the declaration.
- `ward:java/package-case` leaves the `standard` and `strict` presets (#674). It now reports the same place as `ward:java/package-name`, which stays and also finds every uppercase package name, so a preset reports an uppercase package once instead of twice (as #599 does for other duplicates). It stays in the catalog and can be selected with `include`.

## [0.11.0] - 2026-11-18

### Added

- Agent prompts that contain a secret are blocked before they are sent (#621). `ward init --prompt-hook` and `ward integrate --prompt-hook` add the prompt event to the Claude Code, Codex, Cursor, Gemini and Factory Droid hooks and write `[checks.secrets.prompts]`; the `ward:secrets` rules scan the message and its attached files, and a prompt is blocked when the scan fails for any reason, with a message that names no prompt content. The `[checks.<check>.prompts]` table is generic, and only `secrets` supports it: a `prompts` table on another check is a configuration error.
- `ward init --shared-hooks[=<dir>]` writes the quality hooks into a committed folder (`.githooks` by default) and points `core.hooksPath` at it, also on an already configured project, so every clone runs the same checks (#619). `--remove-quality-hooks` honours `--dry-run`, and `ward doctor` warns when `core.hooksPath` names a missing folder.
- Java taint follows calls on an interface or abstract receiver to its single project implementor, and values through the fields of one class (#603).
- Taint support for Swift (#605). Swift bodies are lowered to the flow IR, and three taint rules follow a URL query or a server request to a sensitive call: `ward:swift/command-injection` (`Process`, `system`), `ward:swift/sql-injection` (SQLite C API, FMDB, SQLite.swift, GRDB) and `ward:swift/path-injection` (`FileManager`, `FileHandle`, `fopen`). A sanitizing member such as `lastPathComponent` can now be named in a taint specification.
- TypeScript security rules for insecure AWS CDK settings (#606): `ward:typescript/cdk-public-bucket`, `cdk-unencrypted-storage`, `cdk-open-security-group` and `cdk-wildcard-iam-policy`.
- `ward:python/argument-injection` (CWE-88) reports a tainted value passed as an option to a command (#636).
- Kotlin taint tracks `this` and implicit receivers in scope functions and infers receiver types from the declarations of the file (#635).

### Changed

- A preset never reports the same place twice for the same reason (#599): 113 rules that duplicate another rule leave the presets and stay in the catalog (`presets/duplicates-dropped.txt`).
- Swift rules follow Swift conventions instead of Java ones (#596). `constant-name` expects lowerCamelCase and `class-type-parameter-name` and `method-type-parameter-name` expect UpperCamelCase names, as the Swift API Design Guidelines name them. `hidden-field` also leaves the parameters of an initializer with modifiers (`public init(value:)`). `naming` no longer reads `case NAME:` of a switch as a declaration, `custom-import-order` compares only imports of the same `#if` branch, `large-tuple` skips the payload of an enumeration case, `google-right-curly` skips the `else` of a multi-line `guard`, and `for-where` needs the `if` to be the loop body itself. `hard-coded-credential` checks every constant of a declaration with several.
- The native binary uses the `BySpaceAndTime` collector policy, with no heap size built in (#601). On this repository a cold `ward` check with one job spends about 40 s instead of 365 s in garbage collection and finishes about 36 % sooner; peak memory with one job rises from 2.4 GB to 4.0 GB.
- Faster cold analysis (#602, #502): the taint rule rebuilds no graph and parses related bodies once (about 48 % fewer instructions per cold run), the dependency step parses only the languages a selected rule reads, the `forbidden-node` rules of a file share one tree walk, and quick prediction covers more TypeScript constructs and JavaScript (parse time about 12 % lower on `got`, about 30 % on JavaScript files). Findings are unchanged.
- The analysis cache keys a file on its text and the taint summary of the files it calls, instead of the text of its whole dependency closure (#604): an edit elsewhere that keeps the summary keeps the cached result. A cold run computes the summary once more, which costs roughly 20 to 60 % more instructions.
- Native checks report their measured duration (#634).
- `api-compat` reads the baseline revision through one `git ls-tree` and one `git cat-file --batch` process instead of one `git` process per file (#667), and reads only declarations, without method bodies (#670). On this repository the gate goes from about 72 s to 4 s and its peak memory from 2.7 GB to 1.4 GB, with the same findings. A syntax error inside a method body is no longer reported by `api-compat`.
- This repository is formatted by `ward format` in every language and runs the corpus smoke tests in CI (#608, #600). Its pre-push skips the test gates when a push changes no code or file a test reads.

### Fixed

- The native binary without `JAVA_HOME` finds the JDK on `PATH`, through `/usr/libexec/java_home` on macOS or the running JDK; with none, the Java and Kotlin `TYPES` rules are reported as not run and report no finding, so results no longer depend on the environment (#593).
- Python rules report fewer false positives on web applications (#597). `naming` accepts the unittest names (`setUp`, `tearDown`, ...); `unused-method` knows the methods Django calls by name (`clean_<field>`, admin, command and URL-converter hooks); `redefined-builtin` ignores a class attribute such as `help`; `hardcoded-temp-file` skips test files; `constant-name` skips `*.conf.py` and no longer reads a keyword argument of a call as the assignment; `redefined-while-unused` and `unused-import` accept `import a` followed by `import a.b` and the two branches of one `if` or `try`; `used-before-assignment` and `undefined-loop-variable` no longer read the variable of a comprehension as a read of the function; `unused-argument` reads names in f-strings; `type-name` accepts a leading underscore; `too-few-public-methods` skips a `Meta` class. The generic `identifier-case` measure takes `exempt-names`, and `forbidden-node` takes `not-parent-path`. CTFd (Flask) is measured by the new `FlaskCorpusSmokeTest`.
- Java rules report fewer false positives on real code (#627). A field that a method called by the constructor, or a `@BeforeEach`-style method, sets is initialized (`uwf-field-not-initialized-in-constructor`). A zero-length array field is not exposed state (`ei-expose-rep`, `method-returns-internal-array`, `ms-expose-rep`). A project's own `setAccessible` helper is not reflection (`avoid-accessibility-alteration`). A class with an `extends` clause is not reported for a transient field or a missing `Cloneable` (`se-transient-field-of-nonserializable-class`, `clone-method-must-implement-cloneable`, `cn-implements-clone-but-not-cloneable`). `equals` of a subclass of `Number`, `Thread` or `Format` is not asymmetric (`eq-overriding-equals-not-symmetric`). A `long` compared with the `int` limits is a range check (`int-vacuous-comparison`). A parameter given a default value is not a lazy singleton (`non-thread-safe-singleton`). `else`, a comment and `if` is an else-if chain (`control-statement-braces`). `test_clone` and `test_equals` are not `clone` and `equals` (five clone and equals rules). `assert-statement-in-test` reads test sources only, and the one- and two-finding rules of #581 are tightened (see the pull request).
- Kotlin rules report fewer false positives on real code (#628): backticked names and factory functions in `property-name` and `function-name`, spreads of an own vararg in `spread-operator`, extensions as overloads only of the same receiver, and `actual`/`expect` classes in `utility-class-with-public-constructor`.
- TypeScript and JavaScript rules report fewer false positives on real code (#598): scope analysis reads type parameters of call signatures and function types, `infer` and mapped-type variables, destructuring and overload signatures, and `no-unsafe-finally`, `use-global-this`, `no-useless-escape`, `no-unused-template-literal`, `no-sparse-arrays`, `member-name`, `require-await` and `cleartext-transport` are fixed.
- The Java formatter keeps comment spacing and chain continuation, and keeps the member indent of a generic declaration that follows a comment (#629, #640).
- `ward format` run from a subdirectory finds the project root and formats only the files below it (#637).
- The TypeScript grammar accepts `readonly` parameter properties.
- A TypeScript or JavaScript function named with a contextual keyword such as `global` or `async` no longer ends the analysis with a `NullPointerException` (#638).
- Python SQL sinks are matched by the scope facts of the receiver, so a cursor stored under another name is a sink (#636).

### Removed

- `ward:swift/unused-imports` and `ward:swift/missing-switch-default` leave Swift (#596): Swift code does not write the module name it uses, and the compiler rejects a switch that is not exhaustive.

### Known issues

- A cold run of this repository does not fit a 2 GB heap with one job (#641).
- A cold run with `--jobs auto` computes the cache keys of #604 on one thread, so on many cores it can take about three times longer than 0.10.0 (on this repository 110 s against 330 s); with `--jobs 1` it costs about 48 % more instructions (#668).

## [0.10.0] - 2026-11-16

### Added

- `ward-architecture.toml`: the `external` selector names code outside the project, so "the domain does not import the framework" is one rule (#570). `must-not-depend-on = { external = ["org.springframework"] }` reports every import by a selected file of that package or module name, or of a name below it after `.` or `/`, that resolves to no project file. The finding has the id `ward:architecture/dependencies` and sits at the import, in Java, Kotlin, TypeScript, JavaScript, Python and Swift. An entry is a name without `*`; `external` in `select` or in another constraint is a configuration problem.
- `ward init` writes a starter `ward-architecture.toml` when you choose the architecture style (`--architecture`, or the wizard's question) and the project has none: one rule for the style that the `layers` table does not state, with `allow-empty = true`, and a commented `external` example (#570). `--dry-run` shows the file. After that the file is yours: an init that finds it, edited or not, leaves it byte for byte and shows it as kept. An init with the default style writes no file.
- `ward check --jobs <n>` runs up to `n` checks at once, and `--jobs auto` one per processor; the environment variable `WARD_JOBS` sets the same value for Git hooks and CI (#577). `ward-format`, `secrets`, and `ward` without `java-classpath` run next to any other check; every other check still runs one at a time in the order of `ward.toml`. The report, the order of the checks and the exit code do not depend on the value. Without the option nothing changes.
- With `--jobs` (or `WARD_JOBS`) above 1, the `ward` check analyzes several files at once (#585): parsing and the per-file rules run on up to that many threads. The value is one limit for the whole command: a running check and a file under analysis each count as one job. Findings, their order, execution errors and the `.ward` cache do not depend on the value. Without the option the `ward` check works on one thread as before. More jobs need more memory per file under analysis, and less in total than one job on a large project, because the syntax trees of a file are dropped when its rules are done.
- Swift security rules (`cleartext-url`, `weak-hash`, `weak-cipher`, `weak-random`, `hard-coded-credential`, `userdefaults-secret`) report the column of the offending expression: `text-pattern` checks take an opt-in `position = "match"` (#559).

### Changed

- The `ward` check runs its per-file rules on a thread with a stack of 8 MiB, whatever the value of `--jobs` (#585). A file on which a rule ran out of stack on a JVM with the default stack (1 to 2 MiB) can now be analyzed; no other result changes.
- `android-lint` stays an external gate for good (#571): the checks it adds over the native `ward:android/*` rules need resolved types, the merged manifest and resources, Gradle's model or API level tables, and the table in the Android SDK is under a licence that forbids redistribution. The website page of the gate gives the reasons.
- This repository checks its own Java with the `ward` and `ward-format` gates instead of the Checkstyle, PMD, SpotBugs and Spotless Maven plugins (#347, #470). Its sources are formatted with `ward format`.
- The cold analysis is about twice as fast on this repository (427 s to 215 s for the `default` profile, `secrets` 121 s to 21 s, jar), with identical findings (#569): the path allowlist of the `secrets` check is cached per path, the taint rule skips functions with no source or no sink site, and `forbidden-node` tests its structural conditions before it builds the node text.
- Parsing TypeScript is about three to four times faster: the decisions that read hundreds of tokens of lookahead are answered from one or two tokens, with the same syntax trees (#568, #502).
- Parsing Swift is about 100 times faster on real code: the grammar no longer reads to the end of a block at almost every brace (#567).
- Python SQL sinks (`execute`, `executemany`, `executescript`, `mogrify`) match a DB-API cursor or connection receiver only, so `executor.execute` or `pipeline.execute` are not sinks; a cursor stored under another name is not recognized yet (#559, #607). A `subprocess` argument vector without `shell=True` is not command text.

### Fixed

Ward was run on real code in every language, and every fix below adds a case to the rule's fixture. The corpora are only measured, never committed: Apache Commons Lang 3.22.0 and Spring PetClinic for Java (#564), Okio 3.18.2 and Spring PetClinic Kotlin for Kotlin (#565), Healthchecks 5.0.3 for Python (#566), Alamofire 5.12.2 and the Food Truck sample for Swift (#567), and got 16.2.0 next to OWASP Juice Shop for TypeScript and JavaScript (#568). No valid file of any corpus is left without analysis.

- **Files left without analysis.** Swift: 104 of 183 files had syntax diagnostics (`#if` conditions and around cases, keywords as member names, `@Sendable` and `async` function types, `where Self == T`, `A & B`, and more). Kotlin: 27 of 313 Okio files (keywords inside parentheses, lambdas inside parentheses and string templates, unsigned literals, anonymous functions); a class body after a supertype call was read as a trailing lambda. TypeScript: 22 of 96 `got` files (type parameters with a constraint and a default, `override`, `declare`, generic arrow functions, `let x!: T`, mapped types, `||=` and `&&=`, `export type *`, legacy `"\1"` escapes). Java: a string literal of a few thousand characters overflowed the stack in 12 checks; a rule that runs out of stack is now recorded as an error of that rule on that file instead of ending the run. Python: two rules backtracked exponentially on a dictionary literal and never ended.
- **`ward format`.** Swift: `as? T`, `as! T` and `try? x` were written with a detached mark (invalid Swift), offsets broke after an emoji, and 40 corpus files were refused; now none. Python: every file that ends with a blank line was refused. TypeScript and JavaScript: files with legacy octal escapes were refused. Java: a comment right after an opening parenthesis was not stable.
- **Java rules** with false positives on the corpus (findings before → after): `ase-assertion-with-side-effect-method` and `ase-assertion-with-side-effect` (2,405 and 396 → 0, `assertEquals(...)` read as `assert`), `il-infinite-recursive-loop` and `infinite-recursion` (341 and 334 → 0, a call to an overload), `eq-other-no-object`, `use-short-array-initializer`, `non-runtime-annotation`, `dmi-annotation-is-not-visible-to-reflection`, `ms-mutable-array`, `fall-through`, `sf-switch-fallthrough`, `test-class-without-test-cases`, `nm-method-constructor-confusion`, `j-unit-spelling`, `loop-condition-checker`, `unsynchronized-static-formatter`, `sa-local-self-computation`, `unit-test-should-use-test-annotation`, `invalid-javadoc-position`, `dont-use-float-type-for-loop-indices`, `dmi-calling-next-from-hasnext`, `dep-ann`, `missing-deprecated`, `wa-not-in-loop`, `mwn-mismatched-wait`, `rp-c-repeated-conditional-test` and `logic-inversion`.
- **Kotlin rules**: `unused-local-variable` (119 → 0), `javadoc-paragraph` (590 → 1, KDoc is Markdown), `var-could-be-val`, `unnecessary-parentheses-before-trailing-lambda`, `invalid-javadoc-position`, `kdoc`, `unused-parameter`, `property-name`, `variable-declaration-usage-distance`, `double-mutability-for-collection`, `exception-raised-in-unexpected-location`, and a stack overflow in `use-require`. A `text-pattern` rule honours `not-inside`.
- **Python rules**: `hardcoded-password-func-arg` (707 → 0), `method-name` (unittest names), `useless-return`, `single-line-implicit-string-concatenation`, `one-statement-per-line`, `wrong-import-order`, `using-constant-test`, `unused-loop-control-variable`, `unexpected-special-method-signature`, `invalid-first-argument-name-for-method`, `no-method-argument`, `import-shadowed-by-loop-var`, `useless-comparison`, `untrusted-redirect` (new sanitizers `urlencode`, `quote_plus`, `reverse`, `url_for`), `weak-password-hash`, `unpacking-non-sequence`, `unsupported-membership-test`, `static-key-dict-comprehension`, `function-redefined`, `unnecessary-dict-index-lookup`, `unnecessary-list-index-lookup`, `unintentional-type-annotation` and `useless-expression`. `too-few-public-methods`, `too-many-instance-attributes` and `too-many-ancestors` print their numbers instead of `{value}`.
- **Swift rules**: `summary-javadoc` (892 → 3), `abbreviation-as-word-in-name` (1,126 → 453), `javadoc-method`, `unused-closure-parameter`, `unused-local-variable`, `one-statement-per-line`, `identifier-name`, `method-name`, `google-method-name`, `unused-parameter`, `member-name`, `constructors-declaration-grouping`, `control-statement`, `catch-parameter-name`, `left-curly` and `parameter-name`. `hard-coded-credential` needs the name to end with the credential word, so `tokenLabel` or `passwordHint` are not reported (#559).
- **TypeScript and JavaScript rules**: `one-statement-per-line` reads the syntax tree (250 → 0), `adjacent-overload-signatures` and `overload-methods-declaration-order` (96 → 0, getters), `getter-return`, `no-undef-init`, and names used only inside an optional chain are read.
- **Kotlin taint**: the first argument of `with` is the receiver of the lambda, so `with(tainted) { Integer.parseInt(this) }` is not reported (#559).

## [0.9.1] - 2026-11-15

### Added

- `ward:java/coupling-between-objects` reports a class coupled to more than `max` (default 20) distinct types through its declarations: the types of fields, local variables, parameters, loop variables, resources and return types, without primitives and `java.lang` types (#347).

### Changed

- Apache Fory is updated from 1.7.7 to 1.7.8. Its native-image feature now ignores the JSON codecs that the annotation processor generated, including those packaged in dependencies (apache/fory#4146). Ward's native-image configuration no longer lists the generated codecs, Fory's internal types or the packages to initialize at build time.

### Fixed

- `ward:java/collection-incompatible-type` no longer reports `List<UUID>.get(int)`: `get`, `getOrDefault`, `containsKey` and `containsValue` apply only to `Map` types and `indexOf` and `lastIndexOf` only to `List` types (#573). A `methods` entry of `incompatible-argument` may end with `@key` to name the declaring types it applies to.
- `ward:java/infinite-recursion` and `ward:java/il-infinite-recursive-loop` no longer report `return new Customer(...)` in a method named `newCustomer`: the check compares tokens, not the text of the statement without whitespace (#573).
- `ward:java/j-unit4-test-not-run`, `j-unit4-set-up-not-run` and `j-unit4-tear-down-not-run` report only a file that uses JUnit 4 (an import of `org.junit` other than Jupiter, or of `junit.framework`) and stay silent when it imports `org.junit.jupiter`; a public `test...` method with parameters is never a missing `@Test` for `unit-test-should-use-test-annotation` either (#573).
- `ward:java/law-of-demeter` trusts a call that returns the type of its receiver (builders), a receiver or call result whose type is in `java.` or `javax.` (`Optional`, streams, strings), a record receiver and a getter without arguments. The new option `trusted-types` lists patterns of further types to trust (#573).
- `ward:java/static-or-default-interface-method`, which is about Android before 7.0, moves from the `standard` preset to `strict`: a rule sees one file and not the project, so it cannot tell an Android project from another (#573).
- `ward:java/cwo-closed-without-opened` no longer reports `lock.unlock()` in a method that calls a method of the same file that acquires that lock, such as a private `tryLock()` (#573).
- A `forbidden-node` rule whose pattern starts with a keyword (`^new(...)`, `^if(`, `^for`, ...) now needs that keyword as the node's first token, so a call to `newBoolean(...)` or `iffy(...)` is no longer read as `new Boolean(` or `if(`. This stops `ban-class-loader`, `dead-thread`, `dm-boolean-ctor`, `dm-number-ctor`, `dm-string-ctor` and `dp-create-classloader-inside-do-privileged` from reporting calls to methods named `newX` (#573).
- `ward:java/control-statement-braces` decides on the statement's syntax nodes instead of its text, so a call such as `document.parts()` or `doStatement(...)`, and a string with a parenthesis such as `endsWith(")")`, are no longer reported as a body without braces.
- `ward:java/while-loop-with-literal-boolean` reports `while (false)` and `do ... while (true)` or `while (false)`, as PMD does, and no longer a plain `while (true)`.
- `ward:java/for-loop-can-be-foreach` reports only a loop that starts at `0`, whose element is not assigned, and whose `.get(i)` receiver is known to be an `Iterable` (an array needs no type); `JsonTree.get(i)` and `array[i] += x` are no longer reported. The rule now has the `TYPES` capability.
- `ward:java/logic-inversion` no longer reports `!(x instanceof Map<?, ?> m)`, whose `<` and `>` are type arguments.
- `ward:java/confusing-ternary` no longer reports `if (x != null) ... else ...`, as PMD does not.
- `ward:java/labeled-statement` no longer reports a statement that starts with a method reference such as `Type::method`.
- `ward:java/premature-declaration` stops at a statement with a call or a creation that does not throw, as PMD does, and no longer reads the words `return` and `throw` inside string literals and text blocks.
- `ward:java/assignment-in-operand` ignores `=`, `++` and `--` inside string and character literals of the condition.
- `ward:java/avoid-branching-statement-as-last-in-loop` decides on the last statement's syntax node, so a call such as `returnsOf(x);` is no longer taken for a `return`; it also covers `do` loops.
- `ward:java/preserve-stack-trace` reports only `throw new ...` in a catch block, not the rethrow of an existing exception, and a nested catch clause answers for its own throws.
- `ward:java/use-try-with-resources` reports `x.close()` in a `finally` block only when the type of `x` is known to be `AutoCloseable`; an `XMLStreamReader` is no longer reported. The rule now has the `TYPES` capability.
- `ward:java/avoid-throwing-new-instance-of-same-exception` reports only `throw new X(e)` with the caught exception as the sole argument; `throw new X("context", e)` adds context and is not reported.
- `ward:java/j-unit-use-expected` no longer reports a `try` that calls `cursor.fail(...)` or another method named `fail` on an object; only `fail(...)` and `Assert.fail(...)`.
- `ward:java/unit-test-should-include-assert` counts a call to a method named `check...`, `verify...` or `fail` as an assertion, as PMD does.
- `ward:java/do-not-terminate-vm` does not report `System.exit` in a method named `main`, as PMD does.
- `ward:java/unnecessary-warning-suppression` no longer reports a Javadoc comment that only names `NOPMD`.
- `ward:java/test-class-without-test-cases` no longer takes the interface named after `implements` or `extends` for the class's own name (`class Facts implements FactTest`).
- `ward:java/hide-utility-class-constructor` no longer reports a class that extends another class (an exception class), a private class, or a class with an inner class (#347).
- `ward:java/instantiable-utility-class` no longer reports a private nested class, which no other code can construct (#347).
- `ward:java/class-fan-out-complexity` no longer counts the class itself, the types named only as type arguments (`List<Row>`), or the types of a nested record, interface or enum, which are counted for that type (#347).
- `ward:java/data-class` takes the weight of class over the non-private methods, static ones included, as PMD does, and counts `&&` and `||` in its complexity only inside a condition (#347).
- `ward:java/god-class` counts `&&` and `||` in its complexity only inside a condition, as PMD does (#347).
- `ward:java/abstract-class-without-abstract-method` no longer reports an abstract class that extends or implements a type (#347).
- `ward:java/implicit-functional-interface` no longer counts a `static` or `private` method as abstract when its modifier sits before an annotation, and leaves an interface that extends another one, whose inherited methods are unknown (#347).
- `ward:java/override-both-equals-and-hashcode` reads `equals(final Object other)` and no longer matches the text of a string literal (#347).
- `ward:java/missing-static-method-in-non-instantiatable-class` no longer reports a nested class, which its enclosing class can construct (#347).
- `ward:java/suspicious-hashcode-method-name` reports only a method whose whole name is `hashCode` in some letter case, not a longer name that ends in `HashCode` (#347).
- `ward:java/more-than-one-logger` counts logger fields, not logger variables in a method (#347).
- `ward:java/method-with-same-name-as-enclosing-class` compares a method name with the class name as written, as PMD does; a field name is still compared ignoring case (#347).
- `ward:java/linguistic-naming` no longer reports a `void` method named `is...`, `has...`, `can...`, `have...`, `will...` or `should...`, which PMD accepts (#347).
- `ward:java/use-varargs` no longer reports an array parameter that is not the last one, a `byte[]` parameter or `main(String[])`, as PMD UseVarargs does.
- `ward:java/loose-coupling` no longer reports a constructor reference such as `TreeSet::new` or a class literal such as `ArrayList.class`.
- `ward:java/unnecessary-varargs-array-creation` reports an array only when the called method is varargs and the array has the type of the variadic parameter; it needs type facts now (`capability = "TYPES"`).
- `ward:java/internal-api-usage` no longer reports the `com.sun` packages that a JDK module exports as supported API, such as `com.sun.net.httpserver`, `com.sun.management` and `com.sun.source`.
- `ward:java/uc-useless-object` no longer reports a collection whose `add` result is used, as in `if (seen.add(x))`.
- `ward:java/lambda-can-be-method-reference` no longer reports a lambda that only creates an object, which PMD does not report.
- `ward:java/reliance-on-default-charset` no longer reports `new InputStreamReader(new GZIPInputStream(in), charset)`: the charset after a nested call counts as passed.
- `ward:java/unused-return-value` no longer reports the value of a `case X -> value;` of a switch expression.
- `ward:java/enum-comparison` reports an `equals` argument only when the argument itself is an enum, not when an enum is nested in it, as in `equals(List.of(RED))`.
- `ward:java/double-brace-initialization` no longer reports the text of a string literal that looks like `new X() {{`.
- `ward:java/string-instantiation` no longer reports `new String[] {f(text)}`: only the arguments of a class creation count.
- `ward:java/inefficient-string-buffering` reports only calls of `StringBuilder` and `StringBuffer` (it needs type facts now), not an `append` of another type.
- `ward:java/replace-enumeration-with-iterator` reports a class, enum or record that implements `Enumeration`, as PMD does, not each use of the type.
- `ward:java/compare-objects-with-equals` no longer reports `this == other` inside a method named `equals`.
- `ward:java/use-index-of-char` reports only `String.indexOf` and `lastIndexOf`, not `List.indexOf("/")`; it needs type facts now.
- `ward:java/constants-in-interface` leaves an interface that declares a method alone, as PMD's `ignoreIfHasMethods` does.
- `ward:java/explicit-initialization` skips `final` fields, as Checkstyle's `ExplicitInitialization` does.
- `ward:java/unused-local-variable` no longer reports the binding of a `case` pattern such as `case Str str -> 1;`, which Checkstyle's `UnusedLocalVariable` does not support either.
- `ward:java/uwf-field-not-initialized-in-constructor` has the severity `note`: SpotBugs always reports `UWF_FIELD_NOT_INITIALIZED_IN_CONSTRUCTOR` at low priority, so the Medium threshold never shows it.
- `ward:java/singular-field` skips fields a picocli annotation fills, requires that the method assigns the field unconditionally before it reads it, and skips a field the enclosing class of a nested class mentions.
- `ward:java/immutable-field` skips a private field of a nested class that the enclosing class assigns, as PMD reads every use in the file.
- `ward:java/missing-serial-version-uid` reports only a class that implements `Serializable`, not a class whose name contains it.
- `ward:java/hidden-field` does not report a parameter where no instance of the class is in reach: in an anonymous class of a static method, or in a nested interface, enum or record.
- `ward:java/null-assignment` skips the assignment of `null` to a `final` field, as PMD does.
- `ward:java/si-instance-before-finals-assigned` reports only when a constructor or instance initializer reads the static final field assigned late, as SpotBugs does.
- `ward:java/array-is-stored-directly` skips private methods and constructors, as PMD's default `allowPrivate` does.

## [0.9.0] - 2026-11-14

### Added

- `api-compat` compares a multi-module Maven or Gradle build module by module (#560). It discovers the modules of the build at the baseline and in the working tree (Maven `<modules>`, recursive and with profile modules; Gradle `include(...)` of `settings.gradle(.kts)`), reads each module's main roots from its own build file, and names the module in each finding (`[core] p.Client#close: ...`). A new module is not an error, a removed or renamed module reports its types as `type-removed`, and a type that keeps its name but moves to another module is reported as the new `api-compat:type-module-changed`. The new option `modules = ["core"]` limits the compared API to the named module directories. A project with no listed module behaves as before. Gradle `projectDir` remapping, `includeBuild` and `include` calls built from variables or split over lines are not read.
- Kotlin taint analysis: Kotlin gets a control-flow lowering (`fun`, secondary constructors and `init` blocks, with `if`, `when`, loops, `try`, string templates, safe calls, `?:`, named and default arguments, and lambdas kept inside their statement) and the `CFG`, `DATAFLOW` and `TAINT` capabilities, so the eighteen injection rules of Java now run on Kotlin as `ward:kotlin/*`: `sql-injection`, `command-injection`, `path-injection`, `cross-site-scripting`, `untrusted-redirect`, `server-side-request-forgery`, `ldap-injection`, `xpath-injection`, `log-forging`, `header-splitting`, `untrusted-deserialization`, `script-injection`, `expression-injection`, `jndi-injection`, `unsafe-reflection`, `regex-injection`, `environment-injection` and `session-attribute-injection`. They read Servlet requests, Spring `@RequestParam`-style parameters, Ktor calls and `readLine()`, follow values between functions and between Kotlin and Java files (a call in another file names the class: `Helper().run(x)`), and the `standard` and `strict` presets select them as they do for Java (#539).
- Kotlin taint analysis follows more Kotlin: a lambda has its statements in blocks of its own, so a branch inside it keeps its paths apart, `it` and a named parameter carry the receiver's taint, and a sanitizer that is the last expression of `let`, `run`, `with`, `use` or `synchronized` cleans its result (`also`, `apply`, `takeIf` and `takeUnless` give back the receiver); an `if`, `when` or `try` that makes a value joins its branches, and `&&`, `||` and `?:` are branches; `request.parameterMap` is also the call of the Java getter `getParameterMap()`, and a property's initializer, delegate, getter and setter are analysed as bodies; a `val` that holds a new object has that type, and a call on it pairs with the class in another file (#559).
- Java taint analysis follows more flows (#539, #559): through chained receivers such as `response.getWriter().println(value)`; across files, into the methods of the classes a file depends on, with the finding at the call; through a variable, field or parameter whose class is decided; and through a container, array or object that received a tainted value. Two classes with the same simple name are told apart by package. A call with several possible implementations is not followed. `ward:java/hard-coded-password` and `ward:java/cookie-missing-secure` are new, and `ward:java/hard-coded-crypto-key` is now a taint rule that reports where the key is used.
- Python taint rules (#539): `ward:python/sql-injection`, `command-injection`, `code-injection`, `untrusted-deserialization`, `path-injection`, `untrusted-request-url`, `untrusted-redirect` and `template-injection`, with Flask, Django and FastAPI request values as sources.
- The first Swift security rules (#539): `ward:swift/cleartext-url`, `weak-hash`, `weak-cipher`, `weak-random`, `hard-coded-credential` and `userdefaults-secret`. They match text patterns and report a line.
- `ward-architecture.toml`: architecture rules that you write once, with the same text for Java, Kotlin, TypeScript, JavaScript, Python and Swift. A `[[rule]]` selects files (`paths`, `directories`, `exclude-paths`), states one constraint (`must-not-depend-on`, `may-only-depend-on`, `only-accessed-by`, `file-name` or `must-be-in`) and gives a `because` reason; the finding starts with the rule's `name` and ends with its reason. Findings carry the new ids `ward:architecture/dependencies` (at the import that creates the dependency), `ward:architecture/naming` and `ward:architecture/location`. The file is read from the project root when it exists, and `architecture-file` on the `ward` check names another project-relative path. A rule that selects no file (unless `allow-empty = true`), and a dependency rule over a language with no dependency edges in the run (Swift outside a SwiftPM or Xcode project), fail the gate instead of passing. The file holds no commands, so reading it runs nothing, and `ward init` neither writes nor changes it. The schema is published as `ward-architecture.schema.json`. `layers`, `cycles` and `independence` stay in `ward.toml` with their ids and messages.
- Native Android rules, `ward:android/*`, that run in the `ward` gate over `AndroidManifest.xml` and the XML files under `res/` (`layout`, `menu`, `xml`, `values`, `drawable`, `navigation`, `color`), with no Android SDK and no Gradle run: `exported-service`, `exported-receiver` and `exported-content-provider` (an exported component with no permission), `debuggable-application`, `cleartext-transport` (the manifest flag and `cleartextTrafficPermitted` in a network security config), `allow-backup`, `hardcoded-text` and `missing-content-description`. They follow the ids and documented behavior of Android Lint (Apache-2.0); the `standard` and `strict` presets select them. The `android-lint` gate stays for the checks that need the compiled platform API, such as `NewApi`. `tools:ignore` is not honored: turn a rule off in `ward-rules.toml`. `ward:android/unused-resources` reports a string, color, dimension, style or other value, and a layout, menu, drawable, color, navigation or XML file, that no XML file names with `@type/name` and no Java or Kotlin file names as `R.type.name` (a layout also counts as used when its view binding class is named); a resource read only through `getIdentifier` is reported. `AndroidLintParitySmokeTest` runs the real Android Lint over the fixtures; the exported-provider rule now treats a read or a write permission as protection, as Lint does (#550).
- `ward:<language>/duplicate-code` gains the option `max-duplicated-percent` (default `100`, off): when the tokens inside copies, each counted once, exceed that share of the compared tokens of the language, one more finding reports the project (#547). The rule already had `min-tokens`, findings that list every copy, and Java, Kotlin, TypeScript, JavaScript, Python and Swift support. See [duplicate code](website/src/content/docs/configuration/ward-rules.mdx).
- `ward sbom --name <name>` sets the name of the root component.

### Fixed

- The TypeScript frontend parses valid code written without semicolons (#562). `return g(x)` before a closing brace of an arrow function, interface and type-literal members and class properties on separate lines, `x as T[]`, `x as [A, ...B[]]`, generic calls such as `signal<T[]>([])`, class members such as `static async f()`, `async *g()`, `declare x?: T` and `x!: T`, `.is(...)` calls, and a template literal inside an object literal inside a template substitution no longer report "the unit has syntax errors", so the `ward` gate now analyses those files. Contextual keywords (`satisfies`, `accessor`, `get`, `set`, `using`, `asserts`, `infer`, `out`, `global`, `is`) are lexer tokens that an identifier may still be, because a parser predicate that is not at the start of a rule is invisible to prediction. On OWASP Juice Shop v20.4.0, 151 of 681 files were not analysed; now 30, all code snippets that are not complete units.
- `ward:architecture/layers` now checks Kotlin files: a Kotlin import of a `forbidden` layer from a `from` layer is reported, in Kotlin-only and mixed Java and Kotlin projects, and Kotlin sources under `src/test` are skipped as Java ones are. The rule and the graph rules declared the `SYMBOLS` capability, which the Kotlin frontend does not provide, so Kotlin could not be added to their languages; they now declare `SCOPES`, the capability they read dependency edges through. `ward:architecture/cycles` and `ward:architecture/independence` already reported Kotlin files, because they run over the whole dependency graph (#558).

### Changed

- The `layers` section of the gates page no longer says that Swift is not covered: the rule has covered Swift since 0.6.0.
- **Breaking (alpha):** The `sonar` gate is removed. `ward init` no longer offers it and writes no `sonar-maven-plugin` entry and no `org.sonarqube` Gradle plugin; `--gate sonar` and `uses = "sonar"` are rejected as an unknown gate, and a check whose command runs `sonar:sonar` or `sonarqube` is a plain command check. The plugin entry in your build file is yours to remove. Migration: select `ward:<language>/duplicate-code` and the `ward` and `crap` gates for duplication, style and complexity. Ward does not replace SonarQube's history, dashboards or pull request decoration (#547).
- **Breaking (alpha, no migration):** the `zap` gate type is removed, the way `semgrep` is, and Ward offers no dynamic scanning (DAST). A `ward.toml` with `uses = "zap"` is a configuration error (exit `2`) that lists the supported types, and `ward init --gate zap` fails as an unknown gate. A check whose `command` runs `zap-baseline.py` or another ZAP script is a plain `command` check: Ward reports its exit status, extracts no findings, gives no install guidance and no longer requires a `-t` target. Also removed: the `<TARGET_URL>` placeholder, the init option, the install-catalog entry, the doctor probe and the command type inference. Static security rules of the `ward` gate cover cookie flags, CSRF, CORS, clear-text transport and certificate checks in code. The security page of the docs now lists the network requests Ward makes: the update check and the OSV download of `vulnerabilities`.
- The root component of `ward sbom` is named after the project (Maven `artifactId`, Gradle `rootProject.name`, `package.json` `name`, `pyproject.toml` project name, `Package.swift` package name) instead of the folder, so the same project gives the same SBOM in any checkout. A project that declares no name keeps the folder name. `ward licenses` never used the folder name.

## [0.8.0] - 2026-11-13

### Added

- Native OpenAPI lint rules, `ward:openapi/*`, for OpenAPI 3.0 and 3.1 documents in YAML or JSON: the OpenAPI 3.x rules of Spectral 6.17.1 (`spectral:oas` with every rule) and of its OWASP ruleset 2.0.1, with Spectral's severities, positions and messages, a JSON Schema validator for the document and the examples, and `$ref` resolution inside the project (#522). `ward rules list` shows them, and `ward-rules.toml` configures them.
- The `secrets` check (`uses = "secrets"`), native secret detection that needs no executable: the 222 rules of the Gitleaks 8.30.1 default configuration run inside Ward as `ward:secrets/<gitleaks-rule-id>`, over every text file, in the fast profiles like `ward-format`. Findings carry the rule, file, line and column and never the secret or any source text. Options: `exclude-paths`, `scan-history` and `history-since` on the check, and `entropy` and `exclude-paths` per rule in `ward-rules.toml` (#516).
- `ward check` text output shows what the `ward` gate checks: one result line per rule category (`✓ ward · style`, `✗ ward · correctness — 3 errors`) instead of the single `ward` line, and on an interactive terminal the running line names the current phase (`… ward: analyzing 12 of 812 files with 431 rules`). JSON and SARIF output are unchanged.
- The `crap` check (`uses = "crap"`) scores every function as `complexity^2 * (1 - coverage)^3 + complexity` and fails the functions above `max` (default 30). Complexity is the value of the language's complexity rule; coverage is read per line from a JaCoCo XML or lcov report, by default at the build tool's conventional path, or from `report`. The gate runs no tests, treats a missing, unparseable or stale report as an execution error, and is opt-in.
- `ward init --gate crap` offers the `crap` gate for Maven, Gradle, Vitest, Jest, Bun and Python projects, after the gate that produces the coverage data. No preset selects it. It is not offered for Swift, Android and Angular (`ng test`) projects.
- The native `vulnerabilities` check (`uses = "vulnerabilities"`): it matches the resolved dependencies of every toolchain against OSV advisories, with the version ordering of Maven, semver and PEP 440. Options `minimum-severity` and `max-age-days`. A reduced copy of each advisory database lives under `.ward/cache/vulnerabilities/`. `ward check --offline` makes no network request, and `ward vulnerabilities update` refreshes the databases (#519).
- Native `license` gate for Maven, Gradle, Node, Python and Swift projects: it checks the licenses of the resolved dependencies against a deny or allow policy in `[checks.license]` (`deny`, `allow`, `exceptions`, `scopes`, `unknown`), reading only local metadata. `ward sbom` writes a CycloneDX 1.6 JSON bill of materials and `ward licenses` the third-party license notice (#520).
- `ward licenses` bundles the full text of the Eclipse Public License 2.0, so a notice with EPL-2.0 dependencies carries the license itself. Ward's own `THIRD-PARTY-LICENSES` now includes that text for the Eclipse JDT libraries it ships.
- The `build-policy` check (`uses = "build-policy"`) runs the native `ward:build/*` rules over the build files of Maven, Gradle, Node and Python projects without starting a process: `plugin-version-pinned`, `no-dynamic-version`, `minimum-build-tool-version`, `duplicate-dependency-declaration`, `dependency-convergence` and `require-upper-bound`. The last two read the versions that Maven requested before it chose one, with the defaults of Maven Enforcer's `dependencyConvergence` and `requireUpperBoundDeps` (every scope, the Maven version order), and `EnforcerParitySmokeTest` runs the real plugin over their fixtures. `ward init --preset strict` selects both for Maven projects. See [Build policy rules](website/src/content/docs/reference/build-policy-rules.mdx) (#521).
- Native OpenAPI breaking-change rules `ward:openapi/<check id>`, one for each error-level check of oasdiff 1.37.0 that Ward can evaluate (346 of 359; the others are listed as not applicable in the rule catalog with their reason). Each has a base and revision fixture whose result a real oasdiff run confirmed; the opt-in `OasdiffParitySmokeTest` and the `oasdiff-parity` CI job keep them in step (#523).
- Ward's own security rules, `ward:<language>/<weakness>` in the category `security`, so a project needs no external source scanner: 66 rules written from the MITRE CWE and the JDK, Node.js, Python and framework documentation. Java has 13 taint rules (`cross-site-scripting`, `untrusted-redirect`, `server-side-request-forgery`, `ldap-injection`, `xpath-injection`, `log-forging`, `header-splitting`, `untrusted-deserialization`, `script-injection`, `expression-injection`, `jndi-injection`, `unsafe-reflection`, `regex-injection`) and 17 declarative rules (weak hash, cipher, ECB mode, RSA padding and key size, insecure random, hostname and certificate checks, TLS protocol, clear-text transport, JWT verification, hard-coded password, XML entities, deserialization settings, CSRF, CORS, cookie flags). JavaScript and TypeScript have 10 taint rules and 18 declarative rules, and Python has 8 declarative rules. Rules that report injection, broken cryptography, certificate bypass, unsafe deserialization or hard-coded credentials are `error` in `standard` and `strict`; hardening rules are `warning` in `strict` only. Taint is intra-procedural, as for the existing injection rules. Every rule has a catalog row with its CWE ids and sources; see [security rules](https://github.com/RicardoRB/ward-ai/blob/main/website/src/content/docs/reference/security-rules.mdx).
- The existing `sql-injection`, `command-injection` and `path-injection` rules of Java, and `command-injection` of JavaScript and TypeScript, gain sinks: Hibernate `Session` and jOOQ `DSLContext` plain SQL, Commons Exec `CommandLine`, `PrintWriter`, `PrintStream` and `ZipFile` file names, `shelljs` and `execa`; and `sql-injection` is a new rule of JavaScript and TypeScript.
- `api-compat` is a native check for Java and Kotlin. It compares the public API of the main sources in the working tree with the same sources at a baseline Git revision, `base` or the latest release tag, and reports incompatible changes as `api-compat:<kind>` findings (#526). It runs no build, no external tool and no network access; `[checks.api-compat]` takes `base` and `include`. Init offers it to Java and Kotlin projects with a release tag and the generated CI workflow fetches full history and tags. Kotlin visibility (`internal`, `private`), modality (closed by default), `object`, `data class`, properties as accessors, top-level declarations, nullability and default arguments are part of the model; `nullability-narrowed` and `default-argument-removed` are new kinds. The documented limits of the Kotlin reader are in the gates reference.
- The taint rules follow calls between the functions of one file, to a depth of four calls (a function that returns a source value is a source for its callers, and a function whose parameter reaches a sink is a sink for that argument), and Java types imported with a wildcard (`java.io.*`, `java.sql.*`, `javax.servlet.http.*` and the other JDK and servlet packages Ward lists) resolve to their receiver types. The Java sources now include the environment, system properties, standard input, sockets, database results and files. On the Juliet Java 1.3 suite the injection rules find about 22% to 34% of the cases that were all missed before (see `benchmark/security-report.txt`); flows across classes, through fields and through the response writer are still missed. A taint specification qualifier that starts with `*` matches the end of the qualifier text.
- Security rules for the groups the Semgrep removal left uncovered. Java: `ward:java/identity-cipher` (`NullCipher`), `static-iv`, `constant-gcm-nonce`, `unauthenticated-cbc` (CBC with padding), `environment-injection` and `session-attribute-injection`. JavaScript and TypeScript (Express and Node `crypto`): `cookie-missing-secure`, `cookie-missing-http-only`, `cookie-missing-same-site`, `cookie-broad-scope`, `missing-frame-protection`, `unfinished-aead`, `weak-gcm-tag-length` and `weak-argon2-parameters`. Not provided: a cookie-expiry rule (a cookie with no expiry is a browser-session cookie, and the matching CWE is deprecated), a reused-IV rule that follows a constant held in a field, and AWS CDK rules (Infrastructure as Code, out of scope).

### Changed

- **Breaking (alpha):** The `enforcer` gate is removed. `ward init` no longer offers it and writes no `maven-enforcer-plugin` entry, no `config/enforcer-rules.xml` and no Gradle equivalent (on Gradle the gate ran `gradle check`); `--gate enforcer` and `uses = "enforcer"` are rejected as an unknown gate, the `compliance` legacy identifier is no longer read, and a check whose command runs `enforcer:enforce` is a plain command check. Re-running init removes a `config/enforcer-rules.xml` that carries Ward's marker and keeps and reports one you edited; the plugin entry in `pom.xml` is yours to remove. Migration: replace `[checks.enforcer]` with `build-policy` and select `build.dependency-convergence` and `build.require-upper-bound` in `ward-rules.toml` (`ward init --preset strict` does it for Maven); see [moving from the `enforcer` gate](website/src/content/docs/reference/build-policy-rules.mdx).
- **Breaking (alpha, no migration):** the `semgrep` gate type is removed, the way `gitleaks` is. A `ward.toml` with `uses = "semgrep"` is a configuration error (exit `2`) that lists the supported types, and `ward init --gate semgrep` fails as an unknown gate. A check whose `command` runs Semgrep is a plain `command` check: Ward reports its exit status, extracts no findings and gives no install guidance. Delete the `uses` key to keep running it that way. Also removed: the Semgrep step of the generated CI workflow, its partial-check table, its install-catalog entry, its doctor probe and its command type inference. Use the security rules of the `ward` gate instead.
- **Breaking (alpha, no migration):** Ward removes the 131 rules that were written from rows of the Semgrep registry (59 for Java, 72 for JavaScript and TypeScript), because the registry rules are under the Semgrep Rules License, which does not allow distributing them. Their rule files, fixtures, taint specifications, catalog rows, the pinned id list and the Semgrep parity tests are deleted, and the ids leave the `ward-rules.toml` schema and the rule reference. A `ward-rules.toml` that names a removed id is invalid: `[select]` reports `unknown rule` and a `[rules.<id>]` table reports `unknown rule id` (exit `2`); remove the id. The `standard` and `strict` presets lose all 131. A check whose command runs Semgrep still works as a plain command check. Detection that is lost, and the rule of Ward's own security rules that now covers part of it:
  - Java, weak or broken cryptography (MD5, SHA-1, SHA-224, DES, 3DES, RC2, RC4, Blowfish key size, default AES, null cipher, CBC padding oracle, GCM nonce reuse, static initialization vector): covered in part by `ward:java/weak-hash`, `weak-cipher`, `weak-key-size` and `ecb-mode`; no replacement for the null cipher, the CBC padding oracle, GCM nonce reuse and the static initialization vector.
  - Java, RSA without padding: `ward:java/rsa-without-padding`.
  - Java, unencrypted sockets, plain-HTTP requests, insecure SMTP and weak SSL contexts: `ward:java/cleartext-transport` and `weak-tls-protocol`, narrower for sockets and SMTP.
  - Java, JWT `none` algorithm, decode without verify and hard-coded secrets: `ward:java/jwt-without-verification` and `hard-coded-password`.
  - Java, unsafe Jackson and JMS deserialization: `ward:java/untrusted-deserialization` and `unsafe-deserialization-settings`.
  - Java, XML external entities (`DocumentBuilderFactory`, `SAXParserFactory`, `TransformerFactory`, `XMLInputFactory`): `ward:java/xml-external-entities`.
  - Java, SQL injection variants (JDBC, Spring, JBoss) and operating-system command, environment and file-path injection from request data: the existing `sql-injection`, `command-injection` and `path-injection` rules; no replacement for environment and session injection.
  - Java, reflected HTML and direct response writing: `ward:java/cross-site-scripting`, narrower.
  - Java, open redirect, response splitting, LDAP, XPath and log forging: `ward:java/untrusted-redirect`, `header-splitting`, `ldap-injection`, `xpath-injection` and `log-forging`; no replacement for URL host and session taint.
  - Java, MD5 as a password hash: `ward:java/weak-hash`.
  - JavaScript and TypeScript, code injection (`eval`, `vm`, `vm2`, sandbox runners, Puppeteer, Phantom, Chrome remote interface, `child_process`, Deno `run`, string-built code): `ward:javascript/script-injection` and `shell-option`; the existing `command-injection`.
  - JavaScript and TypeScript, SQL injection for Knex, MySQL, `pg` and Sequelize and DynamoDB filters: `ward:javascript/sql-injection` and `nosql-injection` (and the `typescript` ids of the same names), without the library-specific sinks Ward cannot confirm; DynamoDB filters are covered in part by `nosql-injection`.
  - JavaScript and TypeScript, XML external entities (expat, xml2json, libxml): `ward:javascript/xml-external-entities`.
  - JavaScript and TypeScript, unsafe deserialization: `ward:javascript/untrusted-deserialization`.
  - JavaScript and TypeScript, HTML and XSS sinks (`res.send`, raw HTML, template rendering, React unsanitized properties and methods, `dangerouslySetInnerHTML` variants, Angular trust bypasses and disabled SCE): `ward:javascript/dom-xss`, `template-injection` and `unsafe-framework-trust`, narrower; the existing `xss` and `no-dangerously-set-inner-html` stay.
  - JavaScript and TypeScript, open redirects and SSRF: `ward:javascript/untrusted-redirect` and `server-side-request-forgery`.
  - JavaScript and TypeScript, path traversal for `sendFile` and `path.join`: the existing `path-traversal`, narrower; no replacement for directory listing.
  - JavaScript and TypeScript, Express cookie and session settings: `ward:javascript/insecure-cookie`; no replacement for cookie name, domain, path and expiry checks.
  - JavaScript and TypeScript, JWT checks and hard-coded secrets (JWT, session, Passport): `ward:javascript/jwt-without-verification` and `hard-coded-secret`.
  - JavaScript and TypeScript, CORS misconfiguration and wildcard `postMessage`: `ward:javascript/permissive-cors` and `wildcard-post-message`; no replacement for `X-Frame-Options`.
  - JavaScript and TypeScript, TLS verification bypass and plain-HTTP requests: `ward:javascript/tls-verification-disabled` and `cleartext-transport`.
  - JavaScript and TypeScript, cipher IV and tag settings: `ward:javascript/static-iv`; no replacement for the missing `final` of an AEAD cipher or the GCM tag length.
  - JavaScript and TypeScript, unsafe Argon2 configuration, AWS CDK bucket, queue and CodeBuild settings, Intercom user hash: no replacement.
  - Removed Java ids: `blowfish-insufficient-key-size`, `cbc-padding-oracle`, `crlf-injection-logs`, `des-is-deprecated`, `desede-is-deprecated`, `documentbuilderfactory-disallow-doctype-decl-false`, `documentbuilderfactory-disallow-doctype-decl-missing`, `documentbuilderfactory-external-general-entities-true`, `documentbuilderfactory-external-parameter-entities-true`, `ecb-cipher`, `find-sql-string-concatenation`, `formatted-sql-string`, `gcm-nonce-reuse`, `http-response-splitting`, `httpget-http-request`, `httpservlet-path-traversal`, `insecure-jms-deserialization`, `insecure-smtp-connection`, `jackson-unsafe-deserialization`, `java-jwt-decode-without-verify`, `java-jwt-hardcoded-secret`, `java-jwt-none-alg`, `jax-rs-path-traversal`, `md5-used-as-password`, `no-direct-response-writer`, `no-null-cipher`, `no-static-initialization-vector`, `rsa-no-padding`, `saxparserfactory-disallow-doctype-decl-missing`, `servletresponse-writer-xss`, `spring-sqli`, `spring-unvalidated-redirect`, `tainted-cmd-from-http-request`, `tainted-env-from-http-request`, `tainted-file-path`, `tainted-html-string`, `tainted-ldapi-from-http-request`, `tainted-session-from-http-request`, `tainted-sql-from-http-request`, `tainted-sql-string`, `tainted-sqli`, `tainted-system-command`, `tainted-url-host`, `tainted-xpath-from-http-request`, `transformerfactory-dtds-not-disabled`, `unencrypted-socket`, `unvalidated-redirect`, `use-of-aes-ecb`, `use-of-blowfish`, `use-of-default-aes`, `use-of-md5`, `use-of-md5-digest-utils`, `use-of-rc2`, `use-of-rc4`, `use-of-sha1`, `use-of-sha224`, `use-of-weak-rsa-key`, `weak-ssl-context`, `xmlinputfactory-possible-xxe`.
  - Removed JavaScript and TypeScript ids: `aead-no-final`, `angular-bypasssecuritytrust`, `aws-cdk-bucket-enforcessl`, `awscdk-bucket-encryption`, `awscdk-bucket-grantpublicaccessmethod`, `awscdk-codebuild-project-public`, `awscdk-sqs-unencryptedqueue`, `bypass-tls-verification`, `chrome-remote-interface-compilescript-injection`, `code-string-concat`, `cors-misconfiguration`, `create-de-cipher-no-iv`, `deno-dangerous-run`, `detect-angular-element-taint`, `detect-angular-sce-disabled`, `detect-angular-trust-as-method`, `detect-child-process`, `detect-eval-with-expression`, `direct-response-write`, `dynamodb-request-object`, `express-check-directory-listing`, `express-cookie-session-default-name`, `express-cookie-session-no-domain`, `express-cookie-session-no-expires`, `express-cookie-session-no-httponly`, `express-cookie-session-no-path`, `express-cookie-session-no-secure`, `express-expat-xxe`, `express-insecure-template-usage`, `express-jwt-hardcoded-secret`, `express-jwt-not-revoked`, `express-libxml-noent`, `express-open-redirect`, `express-path-join-resolve-traversal`, `express-phantom-injection`, `express-puppeteer-injection`, `express-res-sendfile`, `express-sandbox-code-injection`, `express-sequelize-injection`, `express-session-hardcoded-secret`, `express-ssrf`, `express-third-party-object-deserialization`, `express-vm-injection`, `express-vm2-injection`, `express-xml2json-xxe`, `express-xml2json-xxe-event`, `gcm-no-tag-length`, `hardcoded-jwt-secret`, `hardcoded-passport-secret`, `intercom-settings-user-identifier-without-user-hash`, `js-open-redirect`, `jwt-none-alg`, `jwt-simple-noverify`, `knex-sqli`, `mysql-sqli`, `node-knex-sqli`, `pg-sqli`, `raw-html-concat`, `raw-html-format`, `react-dangerouslysetinnerhtml`, `react-insecure-request`, `react-unsanitized-method`, `react-unsanitized-property`, `require-request`, `res-render-injection`, `sequelize-sqli`, `tainted-html-response`, `tainted-html-string`, `unsafe-argon2-config`, `vm-runincontext-injection`, `wildcard-postmessage-configuration`, `x-frame-options-misconfiguration`.
- **Breaking (alpha):** `openapi-lint` runs these rules and no longer runs the vacuum binary. It takes no `command`: a `command` on it is a configuration error (exit `2`), so remove it from `ward.toml`. `vacuum.conf.yaml` is no longer read or refused, and init, the doctor, the install catalog and the generated CI workflow no longer mention vacuum. A Swagger 2.0 or OpenAPI 3.2 document, a syntax error or an unreadable `$ref` now ends the gate with an execution error.
- **Breaking:** the `gitleaks` gate is removed, with no migration flag. `uses = "gitleaks"` is rejected, a check that runs a `gitleaks` command is a plain `command` check with no findings, and `ward init --gate gitleaks` is an unknown gate: use `--gate secrets`. Init no longer offers or installs Gitleaks, `ward doctor` no longer probes for it, and the generated CI workflow no longer downloads it. The native check scans the working tree; the history is scanned only with `scan-history = true`.
- The coverage minimum lives in `ward.toml` and Ward enforces it for Maven, Gradle, Node and Python. A `coverage` check takes `minimum` (lines, required), `minimum-branches` and `report`, reads the JaCoCo XML or lcov report itself and fails below either minimum; it runs its `command` when it has one and only reads the report when it has none (Node, after the test gate). Branch coverage is read from JaCoCo XML and lcov. A missing, unparseable, truncated, stale or branchless report is an execution error, never a pass. Init writes no minimum into `pom.xml`, the Gradle build, a Vitest or Jest config, `bunfig.toml` or `.coveragerc`, and removes the Ward-written `jest.config.mjs` and `bunfig.toml` of earlier versions (with the marker) and rewrites a Ward-written `vitest.config.mjs` without its threshold. Node presets gain a `coverage` check after the test gate (not for Angular `ng-test`); Python's `coverage` command is now `coverage lcov -o .ward/reports/coverage.lcov`.
- **Breaking (alpha, no migration):** a `coverage` check without `minimum` is a configuration error, and a command that only contains `jacoco:check`, `jacocoTestCoverageVerification` or `coverage report` is a plain `command` check, no longer `coverage`; the generated commands are `jacoco:report`, `jacocoTestReport` and `coverage lcov`.
- **Breaking (alpha, no migration):** Python `strict` measures 85% of lines and 75% of branches separately, not coverage.py's combined 85% total, so a project at 85% combined can fail the branch minimum.
- **Breaking (alpha, no migration):** a multi-module Maven or Gradle build is checked as one total over every module's report, not per module.
- **Breaking (alpha, no migration):** the `trivy`, `dependency-check` and `pip-audit` gates are removed, with their init offers, the Trivy install and cache steps of the generated CI workflow, the `dependency-check` plugins of the Maven and Gradle tool configuration, the doctor checks of `NVD_API_KEY` and OSS Index, and their pages in the documentation. A check that runs one of those tools is now a plain `command` check; `uses = "trivy"`, `"dependency-check"` or `"pip-audit"` is a configuration error. Use `vulnerabilities` instead (#519).
- **Breaking (alpha, no migration):** the `license` gate no longer runs a build plugin. A `license` check that sets `command` is a configuration error, a license Ward cannot find or recognize now fails the gate (`unknown = "warn"` only warns), and init no longer writes `license-maven-plugin`, `com.github.jk1.dependency-license-report`, `licenseMerges` or `licenseReport` (#520).
- **Breaking (alpha, no migration):** `openapi-diff` and `openapi-compat` compare the spec with Ward's own rules instead of running `oasdiff`. A `command` on either gate is now a configuration error (exit `2`); remove it. Init no longer offers or installs oasdiff, `ward doctor` no longer looks for it, and `.oasdiff.*` files and `OASDIFF_CONFIG` are ignored. A spec, reference or Git read failure at either side of the comparison is an execution error (#523).

### Removed

- **Breaking (alpha):** `ward init` no longer adds the japicmp Maven plugin or the `me.champeau.gradle.japicmp` Gradle plugin, and `api-compat` no longer depends on `<distributionManagement>` or a published artifact: it compares sources with the latest release tag for Java and Kotlin (#526). Existing build files that already declare japicmp are left alone.
- **Breaking (alpha, no migration):** The OpenSpec integration. Ward no longer ships the `openspec`, `openspec-archived` and `openspec-junit-traceability` check types, the `root` setting of a check, the `ward spec` commands (`validate`, `guard`, `enforce`), `--exclude-spec` of `ward check` and `ward hook claude-code`, `--tool` and `--openspec-validation` of `ward init`, the OpenSpec installer and its step in the generated CI workflow, the OpenSpec checks of `ward doctor`, and the approved-artifact guard of every agent integration with its `PreToolUse` registrations. A `ward.toml` that still names a removed check type is rejected with the unknown-type error that lists the valid types. `ward integrate <agent>` and `--remove` delete the Ward-owned guard files that earlier versions wrote. To keep approved files from agent edits, use the agent's own permission rules or repository protection such as CODEOWNERS.

## 0.7.1 - 2026-11-12 (withdrawn)

This release was withdrawn on 2026-11-15. It shipped rules written from rows of the Semgrep registry, whose license does not allow distribution; its binaries and its tag are removed. Ward 0.8.0 removed those rules.

### Fixed

- A `break` or `continue` outside a loop, or a jump to a label that does not exist, no longer aborts the `ward` gate with `unexpected error`: the jump leaves the body like a `return`, and the other files and rules still run (#530).

## 0.7.0 - 2026-11-11 (withdrawn)

This release was withdrawn on 2026-11-15. It shipped rules written from rows of the Semgrep registry, whose license does not allow distribution; its binaries and its tag are removed. Ward 0.8.0 removed those rules.

### Added

- Five native Java rules that this repository's Checkstyle and PMD configuration enforces and Ward lacked: `ward:java/simplify-boolean-expression` (`x == true`, `x && true`, `c ? true : false`), `ward:java/unnecessary-parentheses` (precedence-clarifying parentheses are not reported), `ward:java/unused-private-field`, `ward:java/final-parameters` (a parameter the body uses and never assigns) and `ward:java/avoid-no-argument-super-constructor-call`. `ward:java/unnecessary-constructor` is now its own rule (#491).
- Thirteen native Python rules from the optional Pylint extensions, in the `strict` preset: `while-used`, `bad-builtin`, `bad-dunder-name`, `consider-math-not-float`, `consider-using-tuple`, `prefer-typing-namedtuple`, `consider-refactoring-into-while-condition`, `consider-ternary-expression`, `too-many-try-statements` (option `max-try-statements`, default 1), `overlapping-except`, `consider-using-assignment-expr`, `confusing-consecutive-elif` and `eq-without-hash`. Fourteen more Pylint checks are covered by existing rules (#336).
- Option `min-length` for the repeated string literal rules. `ward:java/multiple-string-literals` sets it to 3, so literals shorter than three characters are ignored, as PMD's `AvoidDuplicateLiterals` does; the default 0 keeps the other languages unchanged (#491).

### Changed

- **Breaking (alpha, no migration):** Rule categories are named after what a rule checks, not after the tool it came from. The 46 categories become 16: `accessibility`, `angular`, `architecture`, `complexity`, `concurrency`, `correctness`, `dead-code`, `docs`, `duplication`, `error-handling`, `experimental`, `naming`, `null-safety`, `performance`, `security` and `style`. For example `errorprone`, `bad-practice`, `problem` and `pylint` are now `correctness`; `sizes`, `metrics` and `design` are `complexity`; `javadoc` is `docs`; `mt-correctness` and `multithreading` are `concurrency`; `nullness` is `null-safety`; `a11y` is `accessibility`. Rule ids do not change. Update `categories` in `ward-rules.toml` and `ward rules list --category`; an old name is reported as an unknown category with the list of valid ones.
- The `ward` gate parses each source unit once per run. Type facts for Java, Node and Swift share the gate's parser, and the parse cache is bounded by source size instead of 64 entries. Measured on a 98-file TypeScript project: 457 parses become 98 and parse time drops from 209 s to 69 s, with an identical report (#502).
- The `ward` gate needs much less memory on large Java and Kotlin projects: the members of a class that every file shares are read once, not once per typed expression. On this repository the peak went from 9.0 GB to 3.3 GB with an identical report (#493). The members of a named TypeScript type are cached per file in the same way (#494).

### Fixed

- The `ward` gate no longer crashes with a `NullPointerException` on a JavaScript class that declares a `get` or `set` accessor. A getter is now a property of unknown type for the type-aware rules, and a setter declares nothing, as for TypeScript classes.
- Eleven Java rules reported code that the tool they mirror accepts. They now follow that tool's documented behaviour (#491):
  - `ward:java/avoid-instantiating-objects-in-loops` follows PMD's exemptions, such as `throw new` inside a loop.
  - `ward:java/avoid-literals-in-if-condition` reports only literals that are direct operands of the condition, and ignores `-1` and `0` by default.
  - `ward:java/unused-private-method` counts method references such as `Type::method`, and PMD's exemptions.
  - `ward:java/immutable-field` reports a field only when every write is in its initializer or a constructor, and leaves injected annotated fields alone.
  - `ward:java/magic-number` waives literals that initialize a `final` variable, as Checkstyle does.
  - `ward:java/public-member-in-non-public-type` follows the effective visibility of the member: interface members, `@Override` methods and `main` are not reported, and the finding is on the `public` modifier.
  - `ward:java/signature-declare-throws-exception` reports only an exact `Exception`, and not tests or overriding methods.
  - `ward:java/avoid-deeply-nested-if-stmts` no longer counts each `else if` of a chain as another nesting level; only a plain `else` block adds one, as in PMD.
  - `ward:java/confusing-argument-to-varargs-method` no longer reports a generic varargs method, whose erased parameter hides the inferred element type, or an array passed for a varargs type that an array cannot be an element of, such as `OpenOption...`.
  - `ward:java/declaration-order` now stands only for Checkstyle's `DeclarationOrder`; PMD's `FieldDeclarationsShouldBeAtStartOfClass`, which the same rule used to mirror, is the new rule `ward:java/field-declarations-should-be-at-start-of-class` (a field after a method, constructor or nested type; initializer blocks and nested enums may come first).
  - `ward:java/string-instantiation` reports only `new String(value)` with a `String` argument, as PMD does, and no longer a `String` built from bytes or characters.

## 0.6.0 - 2026-11-10 (withdrawn)

This release was withdrawn on 2026-11-15. It shipped rules written from rows of the Semgrep registry, whose license does not allow distribution; its binaries and its tag are removed. Ward 0.8.0 removed those rules.

### Added

- Native TypeScript and JavaScript type resolution for the type-aware rules, with no `node` or TypeScript compiler process: types come from the project sources, the `.d.ts` files of the project and of the packages in `node_modules` (`types`, `typings`, `@types/*`) and the library of the installed `typescript` package, and what needs full checking is unknown. Package indexes are kept under `.ward/cache/types/node/`, named by the SHA-256 of the package. The TypeScript grammar now accepts ambient declarations (`declare function` and `declare class`, `declare global`, accessors and index signatures in declarations, labeled tuple elements and assertion signatures).
- Native Java rules `ward:java/no-field-di` and `ward:java/no-standard-streams` in the `strict` preset: a field annotated with `@Inject`, `@Autowired` or `@Resource` is reported, and so is any access to `System.out`, `System.err` or `System.in`. They replace the two checks that only the generated ArchUnit test enforced (#374).
- `ward-rules.toml`, an optional file that selects the rules of the `ward` gate (`[select]`: preset, languages, categories, include, exclude) and tunes them per rule (`max`, name patterns, `severity`, `exclude-paths`), validated with every problem reported by file, table and key and checked by `ward doctor`. `rules-file` in `[checks.ward]` points to another file. A `rules` list in `ward.toml` together with the file is an error. There are no suppressions of any kind (#280).
- `ward-frontend-antlr`, an internal analysis module with ANTLR parsers for Java, Kotlin, TypeScript, JavaScript, Python and Swift. Parsers are generated at build time from grammars pinned by commit, and syntax errors are returned as diagnostics next to a partial tree. No CLI behavior changes.
- `ward format [--check] [--format text|json] [<path>...]`, Ward's native formatter for the sources of Java, Kotlin, TypeScript, JavaScript, Python and Swift, in Ward style and with no external formatter. Each file is checked for syntax, tokens, syntax-tree shape and idempotence before it is written. It writes atomically and keeps file permissions; `--check` writes nothing and exits 1 when a file needs formatting. Settings come from `.editorconfig`. Symbolic links are reported and never rewritten.
- The `ward-format` quality gate (`uses = "ward-format"`, phase FAST), which reports one error per file that `ward format` would change, at its first differing line. Refused files and invalid `.editorconfig` settings are execution errors, never a pass. It supports partial runs and caches results by content and settings.
- `ward:architecture/cycles` and `ward:architecture/independence`, the slice cycle and feature independence rules of the `ward` gate, configured by `[checks.ward.cycles]` and `[[checks.ward.independence]]`. One meaning for Java, Python, TypeScript, JavaScript and Swift: a cycle is reported between two or more slices, the first directory under a source root (#246).

### Changed

- **Breaking (alpha, no migration):** Inside `ward-rules.toml` a rule is named `<language>.<rule-name>` only: `[rules.java.hidden-field]` for its table, and `"java.star-import"` in `[select]` `include` and `exclude`. A table named by the quoted rule id (`[rules."ward:java/hidden-field"]`) or a list entry written as the id (`"ward:java/star-import"`) is a configuration error that names the form to write. `ward init --preset strict` writes `[rules.java.hidden-field]`, `ward rules enable` and `disable` still take the printed id and write the dotted name, and the JSON schema lists only the dotted names. Rule ids are unchanged wherever Ward prints them (findings, JSON, SARIF, `ward rules`) and in the `rules` list of `ward.toml`.
- **Breaking (alpha, no migration):** `ward init` on a TypeScript or JavaScript project (npm, pnpm, Yarn and Bun, `standard` and `strict`, Angular, Turborepo members included) no longer generates ESLint (with typescript-eslint and angular-eslint), Biome's lint or Semgrep's `p/javascript` and `p/typescript` packs: no gate, no config file, no package entry, no script, no partial-run table, and no agent rule for them. It writes `ward-rules.toml` with the preset and the project's languages (`"typescript"`, `"javascript"`), so the `ward` gate applies Ward's rules instead. Ward's rules replace the standard rows of those tools; the Node compatibility matrix expects their findings from the `ward` gate (#343).
- **Breaking (alpha, no migration):** The `swiftlint` gate type is removed. A check with `uses = "swiftlint"` is rejected as an unknown gate type. A `swiftlint lint` command is a plain `command` check, with no structured findings and no learning. Init still removes the Ward-owned SwiftLint files that an earlier init wrote. Ward's own Swift rules (`ward:swift/*`) are unchanged.
- **Breaking (alpha, no migration):** `ward init` on a Swift project (SwiftPM and Xcode, `standard` and `strict`) no longer generates SwiftLint: no `swiftlint` gate, no `.swiftlint.yml`, no `.ward/swiftlint-strict.yml`, no `.ward/swift-tools/` package, no resolve or CI cache step, and no `.ward/swift-tools/.build/` ignore entry. The `ward` check applies Ward's Swift rules instead, and init writes `ward-rules.toml` with `languages = ["java", "swift"]`. Re-running init removes the Ward-owned SwiftLint files of an earlier init and keeps a `.swiftlint.yml` you wrote. Strict Swift runs no `--strict` SwiftLint (#345, #457).
- **Breaking (alpha, no migration):** `ward init` on a Java project (Maven and Gradle, `standard` and `strict`) no longer generates Checkstyle, PMD or SpotBugs: no gate, no rule file under `config/`, no build plugin or block, no partial-run table, and the agent rules no longer quote their limits. The `ward` check applies Ward's Java rules instead, and init writes an ownership-marked `ward-rules.toml` with `[select] preset = "<preset>"` and `languages = ["java"]`. The file is written for every project, so the Ward rules of Kotlin, TypeScript, JavaScript, Python and Swift stay off, and each of those keeps its external tools until its own migration lands (#342, #460). A Kotlin project still gets the `checkstyle`, `pmd` and `spotbugs` gates.
- **Breaking (alpha, no migration):** Ward no longer has a `ruff` gate type. A check with `uses = "ruff"` is rejected as an unknown gate type, and a `ruff check` command is a plain `command` check with no findings. Ruff, Pylint and vulture are removed from the docs as Ward gates; Ward's Python rules replace their lint checks.
- **Breaking (alpha, no migration):** `ward init` on a Python project (uv, Poetry or pip, `standard` and `strict`) no longer offers, selects, pins, configures or documents Ruff: the `ruff` gate is gone from both presets, and init writes no `ruff.toml`, no `ruff` package pin, no Ruff partial-run table and no Ruff agent rule. The `ward-rules.toml` that init writes lists `languages = ["java", "python"]`, so the `ward` check applies Ward's Python rules of the preset. A project's own `ruff.toml` is left unchanged. The `ruff` gate type stays until #452 (#344, #456).
- **Breaking (alpha, no migration):** Ward checks architecture with its own `ward:architecture/*` rules only. `ward init` always writes the `ward` layer, cycle and independence tables (`[[checks.ward.layers]]`, `[checks.ward.cycles]`, `[[checks.ward.independence]]`), and `--architecture-engine` is gone, with no `tool` engine or golden. Init no longer generates an ArchUnit test, a dependency-cruiser config, an Import Linter config or Harmonize rules, and no longer offers the `archunit`, `dependency-cruiser`, `import-linter` or `harmonize` gates; `uses = "archunit"`, `"dependency-cruiser"`, `"import-linter"` or `"harmonize"` is rejected. A `command` check that runs one of those tools still works as a custom check. The strict preset's ArchUnit coding rules are the native `ward:java/no-field-di` and `ward:java/no-standard-streams` rules (#374).
- **Breaking (alpha, no migration):** Ward formats with `ward-format` alone. `ward init` always selects the `ward-format` gate and writes an ownership-marked `.editorconfig` with Ward's defaults when the project has none. The external formatters are gone: the Spotless `format` gate (Maven and Gradle), `prettier`, `ruff-format` and `swift-format`, with their init generation, plugins, packages, config files, finding parsers and partial-run tables. Biome stays as the linter with its formatter off. `ward init` has no `--format-engine` option, and no `tool` engine or golden remains. A `ward.toml` that names one of the removed gates (`uses = "format"`, `"prettier"`, `"ruff-format"` or `"swift-format"`) is rejected with the list of supported types; a `command` check that runs the tool still works as a custom check.
- Ward's Kotlin rules replace detekt and ktlint. Ward never ran either tool, so nothing changes at run time; the docs no longer present them as tools Ward measures against, and a contract test keeps both out of the gates, finding sources, plugins and main classes (#450).
- `ward init --preset strict` writes the cycle and independence tables instead of ArchUnit's cycle rule, dependency-cruiser's `no-circular` and Import Linter's independence contract. Inside one slice, file cycles are not reported (#246, #374).
- The analysis API's `LanguageFrontend.parse` returns a `ParseResult` (syntax tree plus diagnostics) instead of a bare `SyntaxNode`. The analysis API is unreleased, so no released behavior changes.
- The Maven build is a parent project (`ward-parent`) with a `ward-cli` module. Build outputs moved to `ward-cli/target/` (`ward.jar`, `ward`, `ward.exe`); the released binaries and jar keep their names.

### Removed

- **BREAKING:** No macOS Intel (x86_64) binary is published, and `install.sh` stops on an Intel Mac with a message. Native builds use GraalVM Community 25.5, which has no macOS x64 release. On an Intel Mac, build `ward.jar` from source and run it on JDK 25.
- **BREAKING (alpha, no migration):** Ward no longer has the `eslint` and `biome` gate types, their finding sources, or the Semgrep `p/javascript` and `p/typescript` packs. A `ward.toml` that names `uses = "eslint"` or `uses = "biome"` is rejected with the list of supported types, and a `command` check that runs `eslint` or `biome` is a plain command check with no structured findings and no learning. The Semgrep gate stays for Python (#451, #455).
- **BREAKING:** Ward no longer wires Checkstyle, PMD, SpotBugs, Error Prone, NullAway or Semgrep's `p/java` pack. Their gates, finding sources, Maven and Gradle plugin declarations, preset rule files and init defaults are gone. Java and Kotlin projects use the `ward` gate and `ward-rules.toml`; Semgrep stays for TypeScript, JavaScript and Python, each with its own pack.

### Fixed

- Learning (`ward check --learn-after`) tracks the rule findings of the `ward` gate again, as documented. Since the external Java tools were removed it recorded nothing for Java, Kotlin and Swift projects.
- `ward init` on a Maven aggregator without its own sources places the architecture test in the module that owns them.

## [0.5.0] - 2026-11-02

### Added

- Swift support for SwiftPM and Xcode projects, with Swift quality gates and an Xcode version check.
- Android project detection and Android quality gates.
- Java quality gates placed in each module of multi-module builds, and in Kotlin module scripts for Gradle.

### Changed

- Feature code is split by toolchain across the application and infrastructure layers.

## [0.4.1] - 2026-10-31

### Added

- OpenAPI gate recommendations from the detected framework, with pinned tools installed by `init`.
- Turborepo support for other-language members, configured and checked by Ward.

### Changed

- Documentation positions Ward as the quality gate for AI coding agents.

## [0.4.0] - 2026-10-31

### Added

- Python support for `init`, gates, and frameworks, including Python detection and package managers.
- Turborepo workspaces: planning, member scripts, and `turbo.json` tasks written through `ward init`.

### Changed

- `ward.toml` moves to configuration version 2.

## [0.3.0] - 2026-10-29

### Added

- Free-named checks, tool types, and an edit profile.

### Changed

- **Breaking:** the configuration changes to free-named checks and tool types. Projects on the old
  format must migrate their `ward.toml`.

## [0.2.1] - 2026-10-29

### Added

- The `ward-fix` agent skill, which fixes failing gates in the code.
- Framework labels for Maven and Gradle projects, such as Spring Boot, Quarkus, Micronaut, and Helidon.
- Angular 21 and 22 support, and Vue and Svelte matrix cells.
- Explanations for gates that cannot run in the current environment.

### Changed

- Documentation covers TypeScript and JavaScript support.

## [0.2.0] - 2026-10-27

### Added

- TypeScript and JavaScript support: detection, `init`, and Node quality gates (ESLint, `tsc`, Stryker).
- Presets for TypeScript and JavaScript, including a `strict` preset.
- Angular, Vue, Svelte, and Astro setup, with each framework's own type checker.
- Biome support, and dependency-cruiser architecture rules for Node projects.
- A Node compatibility matrix, and a warning for Node versions below 22.
- A Java compatibility matrix, and Java tool versions chosen for the build's JDK.
- Junie CLI integration.

## [0.1.3] - 2026-10-24

### Added

- Windows native executable verification before release.

### Changed

- Mutation testing runs only on changed classes in pull requests. Native checks run on Windows.

### Fixed

- The license and gitleaks gates now catch what they claim to.

## [0.1.2] - 2026-10-24

### Added

- OpenAPI contract gates with vacuum and oasdiff.
- A PowerShell installer and Git Bash support for Windows.
- `init` support for Java projects nested in monorepos.

### Changed

- The website is easier to scan, and CI actions move to Node 24.

## [0.1.1] - 2026-10-22

### Changed

- **Breaking:** the project is renamed from Sentinel to Ward. Commands, configuration, and binaries use `ward`.

## [0.1.0] - 2026-10-21

### Added

- Generated GitHub CI workflow and `AGENTS.md` gate rules from `init`.
- Git quality hooks with JSON output.
- SARIF upload to GitHub code scanning.
- A notice when a newer release is available.
- Learning from recurring rule findings instead of gate failures.

### Fixed

- Compact JSON and SARIF reports from `check`.
- Java 25 compatible PIT configuration from `init`.

## [0.0.11] - 2026-10-19

### Added

- `check` runs only the gates for edited files after each agent edit.

### Fixed

- Partial checks match edited paths reached through symlinks.

## [0.0.10] - 2026-10-18

### Added

- The Sentinel agent skills plugin, with `sentinel-init` and `sentinel-tune`.
- Severity filtering for `check` output.
- Improved gate setup in `init`.

### Fixed

- Files generated by `init` work on real Maven and Gradle projects.

## [0.0.9] - 2026-10-17

### Added

- An exact change plan that `init` shows before it writes, with `--dry-run`.
- Reconfigure pre-fill, availability checks, and progress in the init wizard.

### Fixed

- Optional init questions are asked on a terminal, and unticked preset gates are honored.
- Maven tools are placed correctly, and `pom.xml` is validated before writing.

## [0.0.8] - 2026-10-17

### Added

- Verification of all agent harness integrations, with repaired adapters.
- Native-image compatibility checks in pull requests and releases.

### Fixed

- The build version is reported from native images.

## [0.0.7] - 2026-10-16

### Fixed

- Finding JSON codecs are initialized at build time for the native image.

## [0.0.6] - 2026-10-16

### Added

- Structured findings and SARIF output for `check`.
- Multi-agent harness integrations and OpenCode V2 integration.
- Gradle build support.
- Project-aware quality gate version compatibility.
- `init` quality profiles and Git hooks.
- Apache-2.0 license, with notices shipped in releases.
- A CI provider integration guide.

### Fixed

- The command reference link in the docs.

## [0.0.5] - 2026-10-14

### Added

- OpenSpec validation loop for agent integrations, and the OpenSpec JUnit traceability gate.
- OpenSpec change provenance enforcement, and guards for approved OpenSpec artifacts.
- OpenSpec validation tool integration.

## [0.0.4] - 2026-10-10

### Added

- Invocation-scoped verbose diagnostics.

### Changed

- Comprehensive PMD categories are enabled, and style findings are fixed.

## [0.0.3] - 2026-10-10

### Fixed

- The release publish job.

## [0.0.2] - 2026-10-10

### Added

- A release install script.

### Changed

- The README is rewritten, and docs are checked against the CLI.

### Fixed

- The retired macOS runner is replaced.

## [0.0.1] - 2026-10-08

Initial release, published as `sentinel-ai`.

### Added

- Quality gates for Java projects: format, Checkstyle, PMD, SpotBugs, JaCoCo coverage, PIT mutation
  testing, ArchUnit, Semgrep, gitleaks, Trivy, Enforcer, license, and API compatibility.
- Quality presets, named profiles, and a live quality check report.
- Agent hooks and an OpenCode plugin that run quality checks after agent edits.
- `init` with interactive setup, and native binaries published in releases.
- A bounded quality loop and a typed gate registry.
- Starlight documentation site.

[0.11.3]: https://github.com/RicardoRB/ward-ai/compare/v0.11.2...v0.11.3
[0.11.2]: https://github.com/RicardoRB/ward-ai/compare/v0.11.1...v0.11.2
[0.11.1]: https://github.com/RicardoRB/ward-ai/compare/v0.11.0...v0.11.1
[0.11.0]: https://github.com/RicardoRB/ward-ai/compare/v0.10.0...v0.11.0
[0.10.0]: https://github.com/RicardoRB/ward-ai/compare/v0.9.1...v0.10.0
[0.9.1]: https://github.com/RicardoRB/ward-ai/compare/v0.9.0...v0.9.1
[0.9.0]: https://github.com/RicardoRB/ward-ai/compare/v0.8.0...v0.9.0
[0.8.0]: https://github.com/RicardoRB/ward-ai/compare/v0.5.0...v0.8.0
[0.5.0]: https://github.com/RicardoRB/ward-ai/compare/v0.4.1...v0.5.0
[0.4.1]: https://github.com/RicardoRB/ward-ai/compare/v0.4.0...v0.4.1
[0.4.0]: https://github.com/RicardoRB/ward-ai/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/RicardoRB/ward-ai/compare/v0.2.1...v0.3.0
[0.2.1]: https://github.com/RicardoRB/ward-ai/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/RicardoRB/ward-ai/compare/v0.1.3...v0.2.0
[0.1.3]: https://github.com/RicardoRB/ward-ai/compare/v0.1.2...v0.1.3
[0.1.2]: https://github.com/RicardoRB/ward-ai/compare/v0.1.1...v0.1.2
[0.1.1]: https://github.com/RicardoRB/ward-ai/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/RicardoRB/ward-ai/compare/v0.0.11...v0.1.0
[0.0.11]: https://github.com/RicardoRB/ward-ai/compare/v0.0.10...v0.0.11
[0.0.10]: https://github.com/RicardoRB/ward-ai/compare/v0.0.9...v0.0.10
[0.0.9]: https://github.com/RicardoRB/ward-ai/compare/v0.0.8...v0.0.9
[0.0.8]: https://github.com/RicardoRB/ward-ai/compare/v0.0.7...v0.0.8
[0.0.7]: https://github.com/RicardoRB/ward-ai/compare/v0.0.6...v0.0.7
[0.0.6]: https://github.com/RicardoRB/ward-ai/compare/v0.0.5...v0.0.6
[0.0.5]: https://github.com/RicardoRB/ward-ai/compare/v0.0.4...v0.0.5
[0.0.4]: https://github.com/RicardoRB/ward-ai/compare/v0.0.3...v0.0.4
[0.0.3]: https://github.com/RicardoRB/ward-ai/compare/v0.0.2...v0.0.3
[0.0.2]: https://github.com/RicardoRB/ward-ai/compare/v0.0.1...v0.0.2
[0.0.1]: https://github.com/RicardoRB/ward-ai/releases/tag/v0.0.1

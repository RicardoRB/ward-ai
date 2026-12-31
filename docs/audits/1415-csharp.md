# Documented exceptions of the C# rules (#1415)

The list below is the verdicts before the fixes; see "What was fixed". It covers the implemented C# rules with a counterpart page
on learn.microsoft.com (337 rules, 409 pages, all fetched). All are reviewed: the 92 rules of
`standard`, then the 245 others (`strict` and opt-in). StyleCop rules have no page there and are not in the list.

How it was read: the "When to suppress warnings" section of each page and the sentences that name an
exception, taken out by a script. A page was not read in full, so an exception worded another way can be
missing. `false positive` and `covered` were checked with the built binary on small files written for this,
with a violating control where the rule was silent. For pages without an exception section, the cause
and description of the quality rules and the notes of other pages were read too. `taste` and `would hide a bug` are judgements.
Excluding symbols or types by `.editorconfig` is configuration and is left out.

## Counts, per rule and page

| Verdict | standard | others |
| --- | --- | --- |
| false positive | 6 | 8 |
| covered | 11 | 26 |
| open | 0 | 2 |
| not applicable | 1 | 0 |
| would hide a bug | 5 | 6 |
| taste | 77 | 110 |
| none | 19 | 138 |

## What was fixed

13 of the 14 `false positive` rows and both `open` rows are now left out, each with a passing case and near
variants that are still reported (the antiforgery filter in
`crates/ward-cli/tests/support/csharp_project_exemptions.rs`, the others in the rule fixtures). Where the exception needs more than the code shows, these limits apply:

- An antiforgery filter counts only as a direct statement of the options of `AddControllersWithViews`,
  `AddMvc`, `AddControllers` or `Configure<MvcOptions>`, or of `RegisterGlobalFilters`, in a project with a
  project file and one host where no code takes filters away. A filter in another project does not count.
- `sql-built-from-parameter` is silent only where the whole command text is a sum of string literals and
  `const` names declared in the file, and the file gives every `CommandText` constant text only. A command
  handed to a method that appends to it is not followed.
- A translated lambda is one passed to a call on a value whose written type is `IQueryable` or `DbSet`, one in a
  query expression over such a value, or one declared as `Expression<...>`.
- What the project adds (its filters) is read only for a project Ward knows: one the
  root solution lists, when there is a solution.

## What is left

- `identifier-underscore` (CA1707) still reports underscores in the names of test methods: the owner
  decides whether the rule leaves them out.
- `lock-on-weak-identity` (CA2002) never reports `lock (this)`, on public types either: a missed finding,
  not part of #1415.
- The corpus counts of these rules are not rewritten here; one run does that at the end of the release.

## standard

| Rule | Page | Verdict | Exception |
| --- | --- | --- | --- |
| `account-shared-access-signature` | [CA5375](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca5375) | taste | a judgement the code does not show (trusted input, compatibility, shipped API, application or library) |
| `action-missing-antiforgery` | [CA3147](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca3147) | taste | a judgement the code does not show (trusted input, compatibility, shipped API, application or library) |
| `action-missing-antiforgery` | [CA5391](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca5391) | false positive | `AutoValidateAntiforgeryTokenAttribute` is added as a global filter |
| `action-missing-http-verb` | [CA5395](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca5395) | taste | a judgement the code does not show (trusted input, compatibility, shipped API, application or library) |
| `archive-entry-path-traversal` | [CA5389](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca5389) | taste | a judgement the code does not show (trusted input, compatibility, shipped API, application or library) |
| `argument-exception-message-as-name` | [CA2208](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2208) | taste | a judgement the code does not show (trusted input, compatibility, shipped API, application or library) |
| `braces-required` | [IDE0011](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0011) | none | the page gives no exception the code could show |
| `cancellation-token-not-last` | [CA1068](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1068) | covered | optional parameters, or `ref`/`out` parameters, after the token |
| `certificate-added-to-root-store` | [CA5380](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca5380) | taste | a judgement the code does not show (trusted input, compatibility, shipped API, application or library) |
| `certificate-flows-to-root-store` | [CA5381](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca5381) | taste | a judgement the code does not show (trusted input, compatibility, shipped API, application or library) |
| `certificate-revocation-check-disabled` | [CA5399](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca5399) | none | the page gives no exception the code could show |
| `certificate-revocation-check-disabled` | [CA5400](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca5400) | taste | a judgement the code does not show (trusted input, compatibility, shipped API, application or library) |
| `command-injection` | [CA3006](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca3006) | taste | a judgement the code does not show (trusted input, compatibility, shipped API, application or library) |
| `cookie-missing-secure` | [CA5382](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca5382) | covered | a cookie policy sets `Secure` for every cookie (checked with `insecure-cookie` as control) |
| `cookie-missing-secure` | [CA5383](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca5383) | covered | as CA5382 |
| `dangerous-call-in-deserialization-callback` | [CA5360](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca5360) | taste | a judgement the code does not show (trusted input, compatibility, shipped API, application or library) |
| `dataset-read-xml-in-generated-class` | [CA2361](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2361) | taste | a judgement the code does not show (trusted input, compatibility, shipped API, application or library) |
| `dataset-read-xml-untrusted-input` | [CA2350](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2350) | taste | a judgement the code does not show (trusted input, compatibility, shipped API, application or library) |
| `dataset-read-xml-untrusted-input` | [CA2351](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2351) | taste | a judgement the code does not show (trusted input, compatibility, shipped API, application or library) |
| `dispose-without-base-call` | [CA2215](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2215) | false positive | base `Dispose` is called one level deeper, in a helper |
| `dsa-signature-algorithm` | [CA5384](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca5384) | taste | a judgement the code does not show (trusted input, compatibility, shipped API, application or library) |
| `duplicate-enum-value` | [CA1069](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1069) | none | the page gives no exception the code could show |
| `empty-finalizer-body` | [CA1821](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1821) | none | the page gives no exception the code could show |
| `encryptor-iv-mismatch` | [CA5401](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca5401) | covered | IV from `GenerateIV` (control: constant IV, reported) |
| `encryptor-iv-mismatch` | [CA5402](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca5402) | covered | as CA5401 |
| `equals-without-get-hash-code` | [CA2218](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2218) | none | the page gives no exception the code could show |
| `general-exception-catch` | [CA1031](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1031) | covered | the catch rethrows |
| `hard-coded-certificate` | [CA5403](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca5403) | taste | a judgement the code does not show (trusted input, compatibility, shipped API, application or library) |
| `hard-coded-encryption-key` | [CA5390](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca5390) | none | the page gives no exception the code could show |
| `header-checking-disabled` | [CA5365](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca5365) | taste | a judgement the code does not show (trusted input, compatibility, shipped API, application or library) |
| `html-injection` | [CA3002](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca3002) | taste | a judgement the code does not show (trusted input, compatibility, shipped API, application or library) |
| `ignored-method-result` | [CA1806](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1806) | none | the page gives no exception the code could show |
| `information-disclosure-flow` | [CA3004](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca3004) | taste | a judgement the code does not show (trusted input, compatibility, shipped API, application or library) |
| `insecure-cookie` | [CA5396](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca5396) | covered | a cookie policy sets `HttpOnly` for every cookie |
| `insecure-random` | [CA5394](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca5394) | taste | a judgement the code does not show (trusted input, compatibility, shipped API, application or library) |
| `insecure-xml-processing` | [CA3077](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca3077) | taste | a judgement the code does not show (trusted input, compatibility, shipped API, application or library) |
| `interface-name-prefix` | [CA1715](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1715) | none | the page gives no exception the code could show |
| `javascript-serializer-type-resolver` | [CA2321](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2321) | taste | a judgement the code does not show (trusted input, compatibility, shipped API, application or library) |
| `javascript-serializer-type-resolver` | [CA2322](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2322) | taste | a judgement the code does not show (trusted input, compatibility, shipped API, application or library) |
| `kdf-iteration-count-from-flow` | [CA5388](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca5388) | taste | a judgement the code does not show (trusted input, compatibility, shipped API, application or library) |
| `ldap-injection` | [CA3005](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca3005) | taste | a judgement the code does not show (trusted input, compatibility, shipped API, application or library) |
| `lock-on-weak-identity` | [CA2002](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2002) | not applicable | the Ward rule reports `typeof` and string literals only, never `this`, so also not `lock (this)` on a public type (a missed finding) |
| `method-complexity` | [CA1502](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1502) | taste | a judgement the code does not show (trusted input, compatibility, shipped API, application or library) |
| `mutable-static-field-visible` | [CA2211](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2211) | taste | a judgement the code does not show (trusted input, compatibility, shipped API, application or library) |
| `nan-equality-comparison` | [CA2242](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2242) | none | the page gives no exception the code could show |
| `obsolete-key-derivation` | [CA5373](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca5373) | taste | a judgement the code does not show (trusted input, compatibility, shipped API, application or library) |
| `obsolete-without-message` | [CA1041](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1041) | none | the page gives no exception the code could show |
| `operator-equals-without-equals` | [CA2224](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2224) | taste | a judgement the code does not show (trusted input, compatibility, shipped API, application or library) |
| `path-injection` | [CA3003](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca3003) | taste | a judgement the code does not show (trusted input, compatibility, shipped API, application or library) |
| `process-corrupted-state-exceptions` | [CA2153](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2153) | covered | the catch rethrows |
| `property-assigns-itself` | [CA2011](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2011) | covered | the recursive set is guarded |
| `reference-cycle-in-deserialized-graph` | [CA5362](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca5362) | taste | a judgement the code does not show (trusted input, compatibility, shipped API, application or library) |
| `regex-injection` | [CA3012](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca3012) | taste | a judgement the code does not show (trusted input, compatibility, shipped API, application or library) |
| `request-validation-disabled` | [CA5363](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca5363) | taste | a judgement the code does not show (trusted input, compatibility, shipped API, application or library) |
| `reserved-exception-type` | [CA2201](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2201) | none | the page gives no exception the code could show |
| `rethrow-caught-variable` | [CA2200](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2200) | none | the page gives no exception the code could show |
| `schannel-strong-crypto-disabled` | [CA5361](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca5361) | taste | a judgement the code does not show (trusted input, compatibility, shipped API, application or library) |
| `sealed-method-for-private-interface` | [CA2119](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2119) | taste | a judgement the code does not show (trusted input, compatibility, shipped API, application or library) |
| `security-protocol-selection-disabled` | [CA5378](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca5378) | taste | a judgement the code does not show (trusted input, compatibility, shipped API, application or library) |
| `self-assigned-member` | [CA2245](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2245) | would hide a bug | a self-assignment whose getter has side effects |
| `serialized-type-with-pointer-field` | [CA5367](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca5367) | taste | a judgement the code does not show (trusted input, compatibility, shipped API, application or library) |
| `shared-access-signature-over-http` | [CA5376](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca5376) | none | the page gives no exception the code could show |
| `shared-access-signature-without-policy` | [CA5377](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca5377) | taste | a judgement the code does not show (trusted input, compatibility, shipped API, application or library) |
| `sql-injection` | [CA2100](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2100) | false positive | the whole command text is a constant: `sql-built-from-parameter` reports it with low certainty; stays reported unless proven constant |
| `sql-injection` | [CA3001](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca3001) | taste | a judgement the code does not show (trusted input, compatibility, shipped API, application or library) |
| `stackalloc-in-loop` | [CA2014](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2014) | taste | a judgement the code does not show (trusted input, compatibility, shipped API, application or library) |
| `task-completion-source-options` | [CA2247](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2247) | would hide a bug | a boxed `TaskContinuationOptions` passed as state on purpose |
| `thread-static-initializer` | [CA2019](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2019) | taste | a judgement the code does not show (trusted input, compatibility, shipped API, application or library) |
| `thread-static-instance-field` | [CA2259](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2259) | covered | the interop attributes of the page: the Ward rule checks `ThreadStatic` only |
| `throw-in-finally` | [CA2219](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2219) | none | the page gives no exception the code could show |
| `tls-verification-disabled` | [CA5359](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca5359) | would hide a bug | several delegates on the callback, only the last one counts |
| `token-validation-disabled` | [CA5404](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca5404) | would hide a bug | validation turned off for special token types |
| `token-validator-always-true` | [CA5405](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca5405) | would hide a bug | a validator delegate used for logging |
| `unsafe-dataset-in-deserialized-graph` | [CA2354](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2354) | taste | a judgement the code does not show (trusted input, compatibility, shipped API, application or library) |
| `unsafe-dataset-in-deserialized-graph` | [CA2355](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2355) | taste | a judgement the code does not show (trusted input, compatibility, shipped API, application or library) |
| `unsafe-dataset-in-deserialized-graph` | [CA2356](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2356) | taste | a judgement the code does not show (trusted input, compatibility, shipped API, application or library) |
| `unsafe-dataset-in-serializable-type` | [CA2352](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2352) | taste | a judgement the code does not show (trusted input, compatibility, shipped API, application or library) |
| `unsafe-dataset-in-serializable-type` | [CA2353](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2353) | taste | a judgement the code does not show (trusted input, compatibility, shipped API, application or library) |
| `unsafe-dataset-in-serializable-type` | [CA2362](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2362) | taste | a judgement the code does not show (trusted input, compatibility, shipped API, application or library) |
| `unsafe-dll-search-path` | [CA5393](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca5393) | false positive | `user32.dll`, a Known DLL, with `ApplicationDirectory` |
| `unsafe-reflection` | [CA3011](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca3011) | none | the page gives no exception the code could show |
| `untrusted-deserialization` | [CA2300](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2300) | taste | a judgement the code does not show (trusted input, compatibility, shipped API, application or library) |
| `untrusted-deserialization` | [CA2301](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2301) | taste | a judgement the code does not show (trusted input, compatibility, shipped API, application or library) |
| `untrusted-deserialization` | [CA2302](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2302) | taste | a judgement the code does not show (trusted input, compatibility, shipped API, application or library) |
| `untrusted-deserialization` | [CA2305](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2305) | taste | a judgement the code does not show (trusted input, compatibility, shipped API, application or library) |
| `untrusted-deserialization` | [CA2310](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2310) | taste | a judgement the code does not show (trusted input, compatibility, shipped API, application or library) |
| `untrusted-deserialization` | [CA2311](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2311) | taste | a judgement the code does not show (trusted input, compatibility, shipped API, application or library) |
| `untrusted-deserialization` | [CA2312](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2312) | taste | a judgement the code does not show (trusted input, compatibility, shipped API, application or library) |
| `untrusted-deserialization` | [CA2315](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2315) | taste | a judgement the code does not show (trusted input, compatibility, shipped API, application or library) |
| `untrusted-deserialization` | [CA2326](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2326) | taste | a judgement the code does not show (trusted input, compatibility, shipped API, application or library) |
| `untrusted-deserialization` | [CA2327](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2327) | taste | a judgement the code does not show (trusted input, compatibility, shipped API, application or library) |
| `untrusted-deserialization` | [CA2328](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2328) | covered | `SerializationBinder` is set (the control is reported with low certainty only) |
| `untrusted-deserialization` | [CA2329](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2329) | taste | a judgement the code does not show (trusted input, compatibility, shipped API, application or library) |
| `untrusted-deserialization` | [CA2330](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2330) | taste | a judgement the code does not show (trusted input, compatibility, shipped API, application or library) |
| `untrusted-redirect` | [CA3007](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca3007) | taste | a judgement the code does not show (trusted input, compatibility, shipped API, application or library) |
| `view-state-user-key-missing` | [CA5368](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca5368) | taste | a judgement the code does not show (trusted input, compatibility, shipped API, application or library) |
| `virtual-event-field` | [CA1070](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1070) | taste | a judgement the code does not show (trusted input, compatibility, shipped API, application or library) |
| `visible-instance-field` | [CA1051](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1051) | taste | a judgement the code does not show (trusted input, compatibility, shipped API, application or library) |
| `visible-platform-invoke` | [CA1401](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1401) | none | the page gives no exception the code could show |
| `weak-cipher` | [CA5351](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca5351) | none | the page gives no exception the code could show |
| `weak-cipher` | [CA5358](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca5358) | false positive | `CipherMode.ECB` is only compared, to reject it |
| `weak-hash` | [CA5350](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca5350) | taste | a judgement the code does not show (trusted input, compatibility, shipped API, application or library) |
| `weak-key-size` | [CA5385](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca5385) | taste | a judgement the code does not show (trusted input, compatibility, shipped API, application or library) |
| `weak-pbkdf2-hash` | [CA5379](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca5379) | taste | a judgement the code does not show (trusted input, compatibility, shipped API, application or library) |
| `weak-pbkdf2-iterations` | [CA5387](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca5387) | taste | a judgement the code does not show (trusted input, compatibility, shipped API, application or library) |
| `weak-tls-protocol` | [CA5364](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca5364) | taste | a judgement the code does not show (trusted input, compatibility, shipped API, application or library) |
| `weak-tls-protocol` | [CA5397](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca5397) | false positive | a deprecated protocol is only compared or removed, not enabled |
| `xaml-injection` | [CA3010](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca3010) | none | the page gives no exception the code could show |
| `xml-external-entities` | [CA3075](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca3075) | taste | a judgement the code does not show (trusted input, compatibility, shipped API, application or library) |
| `xml-injection` | [CA3009](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca3009) | none | the page gives no exception the code could show |
| `xml-parsed-without-xml-reader` | [CA5366](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca5366) | taste | a judgement the code does not show (trusted input, compatibility, shipped API, application or library) |
| `xml-parsed-without-xml-reader` | [CA5369](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca5369) | taste | a judgement the code does not show (trusted input, compatibility, shipped API, application or library) |
| `xml-parsed-without-xml-reader` | [CA5372](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca5372) | taste | a judgement the code does not show (trusted input, compatibility, shipped API, application or library) |
| `xml-schema-added-by-url` | [CA3061](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca3061) | taste | a judgement the code does not show (trusted input, compatibility, shipped API, application or library) |
| `xml-schema-read-without-xml-reader` | [CA5371](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca5371) | taste | a judgement the code does not show (trusted input, compatibility, shipped API, application or library) |
| `xml-validating-reader-without-xml-reader` | [CA5370](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca5370) | taste | a judgement the code does not show (trusted input, compatibility, shipped API, application or library) |
| `xpath-injection` | [CA3008](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca3008) | taste | a judgement the code does not show (trusted input, compatibility, shipped API, application or library) |
| `xsl-transform-usage` | [CA5374](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca5374) | taste | a judgement the code does not show (trusted input, compatibility, shipped API, application or library) |
| `xslt-script-enabled` | [CA3076](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca3076) | taste | a judgement the code does not show (trusted input, compatibility, shipped API, application or library) |

## strict and opt-in

| Rule | Page | Verdict | Exception |
| --- | --- | --- | --- |
| `abstract-class-public-constructor` | [CA1012](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1012) | none | the page gives no exception the code could show |
| `access-modifier-declared` | [IDE0040](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0040) | none | the page gives no exception the code could show |
| `accessor-expression-body` | [IDE0027](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0027) | none | the page gives no exception the code could show |
| `anonymous-member-name-inferrable` | [IDE0037](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0037) | none | the page gives no exception the code could show |
| `array-property` | [CA1819](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1819) | open | array property of an attribute class: reported with low certainty only |
| `as-parallel-in-foreach` | [CA1876](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1876) | would hide a bug | `AsParallel` in `foreach` for another reason |
| `assembly-attribute-missing` | [CA1014](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1014) | none | the page gives no exception the code could show |
| `assembly-attribute-missing` | [CA1016](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1016) | none | the page gives no exception the code could show |
| `assembly-attribute-missing` | [CA1017](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1017) | none | the page gives no exception the code could show |
| `assembly-attribute-missing` | [CA1824](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1824) | taste | a judgement the code does not show |
| `async-method-without-await` | [IDE0390](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0390) | none | the page gives no exception the code could show |
| `async-method-without-await` | [IDE0391](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0391) | none | the page gives no exception the code could show |
| `attribute-argument-without-accessor` | [CA1019](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1019) | taste | a judgement the code does not show |
| `attribute-string-literal-unparsable` | [CA2243](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2243) | taste | a judgement the code does not show |
| `attribute-usage-missing` | [CA1018](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1018) | taste | a judgement the code does not show |
| `auto-property-preferred` | [IDE0032](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0032) | none | the page gives no exception the code could show |
| `await-without-configure-await` | [CA2007](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2007) | taste | a judgement the code does not show |
| `base-class-method-hidden` | [CA1061](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1061) | none | the page gives no exception the code could show |
| `base-type-name-suffix` | [CA1710](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1710) | taste | a judgement the code does not show |
| `block-copy-count-in-elements` | [CA2018](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2018) | none | the page gives no exception the code could show |
| `cancellation-check-throw-helper` | [CA2250](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2250) | taste | a judgement the code does not show |
| `cancellation-token-not-forwarded` | [CA2016](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2016) | covered | `CancellationToken.None` is passed on purpose |
| `case-conversion-before-comparison` | [CA1862](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1862) | open | comparison inside an `IQueryable` expression tree: reported with low certainty only |
| `cast-or-of-type-incompatible` | [CA2021](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2021) | none | the page gives no exception the code could show |
| `coalesce-null-check-statement` | [IDE0270](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0270) | none | the page gives no exception the code could show |
| `collection-expression-builder` | [IDE0304](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0304) | none | the page gives no exception the code could show |
| `collection-expression-builder` | [IDE0305](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0305) | none | the page gives no exception the code could show |
| `collection-expression-other` | [IDE0302](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0302) | none | the page gives no exception the code could show |
| `collection-expression-other` | [IDE0303](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0303) | none | the page gives no exception the code could show |
| `collection-expression-other` | [IDE0306](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0306) | none | the page gives no exception the code could show |
| `collection-expression-preferred` | [IDE0300](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0300) | none | the page gives no exception the code could show |
| `collection-expression-preferred` | [IDE0301](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0301) | none | the page gives no exception the code could show |
| `collection-initializer-preferred` | [IDE0028](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0028) | none | the page gives no exception the code could show |
| `comparable-operators-missing` | [CA1036](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1036) | taste | a judgement the code does not show |
| `composite-format-preferred` | [CA1863](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1863) | taste | a judgement the code does not show |
| `compound-assignment` | [IDE0054](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0054) | none | the page gives no exception the code could show |
| `compound-assignment` | [IDE0074](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0074) | none | the page gives no exception the code could show |
| `concrete-type-preferred` | [CA1859](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1859) | taste | a judgement the code does not show |
| `conditional-boolean-literals` | [IDE0075](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0075) | none | the page gives no exception the code could show |
| `configure-await-suppress-throwing-on-task-result` | [CA2261](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2261) | none | the page gives no exception the code could show |
| `constant-array-argument` | [CA1861](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1861) | false positive | a constant array passed once, in a static field initializer |
| `constant-expected-attribute-misuse` | [CA1856](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1856) | taste | a judgement the code does not show |
| `constant-expected-attribute-misuse` | [CA1857](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1857) | taste | a judgement the code does not show |
| `constructor-expression-body` | [IDE0021](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0021) | none | the page gives no exception the code could show |
| `contains-call-redundant-for-sets` | [CA1868](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1868) | taste | a judgement the code does not show |
| `contains-key-before-add` | [CA1864](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1864) | taste | a judgement the code does not show |
| `contains-key-before-remove` | [CA1853](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1853) | taste | a judgement the code does not show |
| `count-async-instead-of-any-async` | [CA1828](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1828) | taste | a judgement the code does not show |
| `count-instead-of-any` | [CA1827](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1827) | taste | a judgement the code does not show |
| `cref-prefix-in-documentation` | [CA1200](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1200) | taste | a judgement the code does not show |
| `cross-platform-intrinsics-preferred` | [CA1516](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1516) | taste | a judgement the code does not show |
| `culture-sensitive-case-conversion` | [CA1304](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1304) | taste | a judgement the code does not show |
| `culture-sensitive-case-conversion` | [CA1311](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1311) | taste | a judgement the code does not show |
| `dead-conditional-code` | [CA1508](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1508) | taste | a judgement the code does not show |
| `deconstructed-variable-declaration` | [IDE0042](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0042) | none | the page gives no exception the code could show |
| `dictionary-keys-contains` | [CA1841](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1841) | taste | a judgement the code does not show |
| `dictionary-try-get-value-preferred` | [CA1854](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1854) | taste | a judgement the code does not show |
| `discouraged-base-type` | [CA1058](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1058) | none | the page gives no exception the code could show |
| `disposable-field-not-disposed` | [CA2213](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2213) | covered | disposed two calls deep |
| `disposable-field-owner-not-disposable` | [CA1001](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1001) | covered | the field is given by the caller, not owned |
| `disposable-lost-before-dispose` | [CA2000](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2000) | covered | `MemoryStream` and `StringReader` |
| `disposable-passed-to-unawaited-task` | [CA2025](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2025) | covered | the task is awaited before disposal |
| `disposable-type-without-finalizer` | [CA2216](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2216) | taste | a judgement the code does not show |
| `dispose-pattern-incomplete` | [CA1063](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1063) | taste | a judgement the code does not show |
| `dispose-without-suppress-finalize` | [CA1816](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1816) | taste | a judgement the code does not show |
| `disposed-guard-throw-helper` | [CA1513](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1513) | taste | a judgement the code does not show |
| `duplicate-indexed-element-initialization` | [CA2244](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2244) | none | the page gives no exception the code could show |
| `dynamic-interface-castable-implementation` | [CA2256](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2256) | none | the page gives no exception the code could show |
| `dynamic-interface-castable-implementation` | [CA2257](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2257) | none | the page gives no exception the code could show |
| `empty-interface` | [CA1040](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1040) | taste | a judgement the code does not show |
| `empty-string-comparison` | [CA1820](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1820) | taste | a judgement the code does not show |
| `empty-string-guard-throw-helper` | [CA1511](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1511) | taste | a judgement the code does not show |
| `end-of-stream-in-async-method` | [CA2024](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2024) | none | the page gives no exception the code could show |
| `enum-flags-attribute-missing` | [CA1027](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1027) | covered | consecutive values |
| `enum-flags-attribute-unjustified` | [CA2217](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2217) | none | the page gives no exception the code could show |
| `enum-generic-overload` | [CA2263](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2263) | taste | a judgement the code does not show |
| `enum-member-prefixed-with-type-name` | [CA1712](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1712) | none | the page gives no exception the code could show |
| `enum-reserved-member` | [CA1700](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1700) | taste | a judgement the code does not show |
| `enum-underlying-type-not-int` | [CA1028](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1028) | taste | a judgement the code does not show |
| `enum-without-zero-value` | [CA1008](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1008) | none | the page gives no exception the code could show |
| `equality-operator-missing-on-value-type` | [CA2231](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2231) | taste | a judgement the code does not show |
| `equality-operator-on-reference-type` | [CA1046](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1046) | taste | a judgement the code does not show |
| `equatable-and-equals-mismatch` | [CA1066](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1066) | taste | a judgement the code does not show |
| `equatable-and-equals-mismatch` | [CA1067](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1067) | none | the page gives no exception the code could show |
| `event-before-after-prefix` | [CA1713](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1713) | none | the page gives no exception the code could show |
| `exception-in-unexpected-member` | [CA1065](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1065) | taste | a judgement the code does not show |
| `exception-standard-constructors-missing` | [CA1032](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1032) | false positive | the standard constructors exist with other access levels |
| `exception-type-not-public` | [CA1064](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1064) | taste | a judgement the code does not show |
| `excessive-class-coupling` | [CA1506](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1506) | taste | a judgement the code does not show |
| `excessive-generic-type-parameters` | [CA1005](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1005) | none | the page gives no exception the code could show |
| `excessive-inheritance-depth` | [CA1501](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1501) | taste | a judgement the code does not show |
| `expensive-logging-argument` | [CA1873](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1873) | covered | guarded by `IsEnabled` |
| `explicit-interface-without-visible-alternative` | [CA1033](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1033) | covered | a visible `Close` stands beside `IDisposable.Dispose` |
| `explicit-tuple-name` | [IDE0033](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0033) | none | the page gives no exception the code could show |
| `field-could-be-readonly` | [IDE0044](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0044) | none | the page gives no exception the code could show |
| `field-initialized-to-default` | [CA1805](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1805) | taste | a judgement the code does not show |
| `file-header-missing` | [IDE0073](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0073) | none | the page gives no exception the code could show |
| `file-program-directive-whitespace` | [CA2267](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2267) | none | the page gives no exception the code could show |
| `file-program-shebang-missing` | [CA2266](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2266) | taste | a judgement the code does not show |
| `file-scoped-namespace` | [IDE0161](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0161) | none | the page gives no exception the code could show |
| `format-argument-count-mismatch` | [CA2017](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2017) | none | the page gives no exception the code could show |
| `format-argument-count-mismatch` | [CA2241](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2241) | none | the page gives no exception the code could show |
| `generic-list-exposed` | [CA1002](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1002) | none | the page gives no exception the code could show |
| `generic-math-interface-implementation` | [CA2260](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2260) | none | the page gives no exception the code could show |
| `global-suppress-message-invalid` | [IDE0076](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0076) | none | the page gives no exception the code could show |
| `global-suppress-message-invalid` | [IDE0077](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0077) | none | the page gives no exception the code could show |
| `hard-coded-security-protocol` | [CA5386](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca5386) | taste | a judgement the code does not show |
| `hard-coded-ssl-protocols` | [CA5398](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca5398) | taste | a judgement the code does not show |
| `has-flag-wrong-enum-argument` | [CA2248](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2248) | none | the page gives no exception the code could show |
| `hash-code-combine-preferred` | [IDE0070](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0070) | none | the page gives no exception the code could show |
| `hex-string-conversion` | [CA1872](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1872) | taste | a judgement the code does not show |
| `hidden-explicit-cast` | [IDE0220](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0220) | none | the page gives no exception the code could show |
| `hidden-explicit-cast-in-source` | [IDE0221](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0221) | none | the page gives no exception the code could show |
| `identifier-contains-type-name` | [CA1720](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1720) | taste | a judgement the code does not show |
| `identifier-incorrect-suffix` | [CA1711](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1711) | none | the page gives no exception the code could show |
| `identifier-matches-keyword` | [CA1716](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1716) | taste | a judgement the code does not show |
| `identifier-underscore` | [CA1707](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1707) | false positive | underscores in the name of a test method |
| `identifiers-differ-by-case-only` | [CA1708](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1708) | none | the page gives no exception the code could show |
| `if-else-assignment-conditional` | [IDE0045](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0045) | none | the page gives no exception the code could show |
| `if-else-return-conditional` | [IDE0046](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0046) | none | the page gives no exception the code could show |
| `immutable-collection-converted-again` | [CA2009](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2009) | none | the page gives no exception the code could show |
| `implicitly-typed-lambda` | [IDE0350](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0350) | none | the page gives no exception the code could show |
| `index-from-end` | [IDE0056](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0056) | none | the page gives no exception the code could show |
| `index-of-contains-comparison` | [CA2249](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2249) | taste | a judgement the code does not show |
| `index-of-zero-comparison` | [CA1858](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1858) | taste | a judgement the code does not show |
| `indexer-argument-type` | [CA1043](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1043) | taste | a judgement the code does not show |
| `indexer-expression-body` | [IDE0026](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0026) | none | the page gives no exception the code could show |
| `inline-out-variable` | [IDE0018](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0018) | none | the page gives no exception the code could show |
| `int-ptr-operator-behavior-change` | [CA2020](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2020) | taste | a judgement the code does not show |
| `internal-type-not-sealed` | [CA1852](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1852) | covered | `InternalsVisibleTo` is set |
| `interpolation-to-string` | [IDE0071](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0071) | none | the page gives no exception the code could show |
| `invalid-format-string` | [IDE0043](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0043) | none | the page gives no exception the code could show |
| `json-element-parse-preferred` | [CA2026](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2026) | none | the page gives no exception the code could show |
| `json-serializer-options-allocation` | [CA1869](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1869) | covered | options cached in a static field |
| `labeled-jump-statement` | [IDE0410](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0410) | none | the page gives no exception the code could show |
| `lambda-expression-body` | [IDE0053](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0053) | none | the page gives no exception the code could show |
| `linq-call-replaceable-by-property` | [CA1826](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1826) | taste | a judgement the code does not show |
| `linq-call-replaceable-by-property` | [CA1829](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1829) | taste | a judgement the code does not show |
| `linq-call-replaceable-by-property` | [CA1836](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1836) | taste | a judgement the code does not show |
| `linq-call-replaceable-by-property` | [CA1860](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1860) | taste | a judgement the code does not show |
| `linq-type-check-and-cast` | [IDE0121](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0121) | none | the page gives no exception the code could show |
| `literal-argument-name` | [CA1507](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1507) | taste | a judgement the code does not show |
| `literal-argument-name` | [IDE0280](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0280) | none | the page gives no exception the code could show |
| `literal-as-localized-argument` | [CA1303](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1303) | taste | a judgement the code does not show |
| `local-function-instead-of-lambda` | [IDE0039](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0039) | none | the page gives no exception the code could show |
| `logger-message-delegate-preferred` | [CA1848](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1848) | none | the page gives no exception the code could show |
| `logging-placeholder-name-pascal-case` | [CA1727](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1727) | taste | a judgement the code does not show |
| `logging-template-malformed` | [CA2023](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2023) | none | the page gives no exception the code could show |
| `logging-template-malformed` | [CA2253](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2253) | none | the page gives no exception the code could show |
| `logging-template-not-static` | [CA2254](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2254) | covered | the template comes from a resource class |
| `lowercase-normalization` | [CA1308](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1308) | taste | a judgement the code does not show |
| `max-response-headers-length` | [CA2262](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2262) | would hide a bug | a large header limit on purpose |
| `member-access-this-qualification` | [IDE0009](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0009) | none | the page gives no exception the code could show |
| `member-could-be-static` | [CA1822](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1822) | covered | the class derives from `MarshalByRefObject` |
| `memory-manager-finalizer` | [CA2015](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2015) | would hide a bug | a finalizer for debugging |
| `method-expression-body` | [IDE0022](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0022) | none | the page gives no exception the code could show |
| `method-expression-body` | [IDE0023](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0023) | none | the page gives no exception the code could show |
| `method-expression-body` | [IDE0024](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0024) | none | the page gives no exception the code could show |
| `method-expression-body` | [IDE0061](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0061) | none | the page gives no exception the code could show |
| `method-should-be-event` | [CA1030](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1030) | taste | a judgement the code does not show |
| `method-should-be-property` | [CA1024](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1024) | covered | the `Get` method has a side effect |
| `modifiers-out-of-order` | [IDE0036](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0036) | none | the page gives no exception the code could show |
| `module-initializer-attribute` | [CA2255](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2255) | taste | a judgement the code does not show |
| `multidimensional-array` | [CA1814](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1814) | taste | a judgement the code does not show |
| `multiple-enumeration` | [CA1851](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1851) | covered | the source is a `List<T>` |
| `namespace-does-not-match-folder` | [IDE0130](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0130) | none | the page gives no exception the code could show |
| `negated-pattern-check` | [IDE0083](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0083) | none | the page gives no exception the code could show |
| `non-generic-collection-type` | [CA1010](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1010) | covered | the type is a dictionary |
| `non-generic-event-handler-delegate` | [CA1003](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1003) | none | the page gives no exception the code could show |
| `non-serializable-field` | [CA2235](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2235) | covered | the field type implements `ISerializable` |
| `null-coalescing-expression` | [IDE0029](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0029) | none | the page gives no exception the code could show |
| `null-coalescing-expression` | [IDE0030](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0030) | none | the page gives no exception the code could show |
| `null-guard-throw-helper` | [CA1510](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1510) | taste | a judgement the code does not show |
| `null-propagation` | [IDE0031](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0031) | none | the page gives no exception the code could show |
| `object-initializer` | [IDE0017](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0017) | none | the page gives no exception the code could show |
| `object-type-check` | [IDE0150](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0150) | none | the page gives no exception the code could show |
| `operator-overload-without-named-alternate` | [CA2225](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2225) | none | the page gives no exception the code could show |
| `or-pattern-equality-chain` | [IDE0078](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0078) | none | the page gives no exception the code could show |
| `out-of-range-guard-throw-helper` | [CA1512](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1512) | taste | a judgement the code does not show |
| `out-parameter` | [CA1021](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1021) | covered | `Try` pattern |
| `overridable-call-in-constructor` | [CA2214](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2214) | none | the page gives no exception the code could show |
| `parameter-name-differs-from-base` | [CA1725](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1725) | none | the page gives no exception the code could show |
| `parentheses-precedence` | [IDE0048](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0048) | none | the page gives no exception the code could show |
| `parentheses-unnecessary` | [IDE0047](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0047) | none | the page gives no exception the code could show |
| `path-combine-overload-preferred` | [CA1877](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1877) | taste | a judgement the code does not show |
| `pattern-matching-over-as-or-is-check` | [IDE0019](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0019) | none | the page gives no exception the code could show |
| `pattern-matching-over-as-or-is-check` | [IDE0020](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0020) | none | the page gives no exception the code could show |
| `pattern-matching-over-as-or-is-check` | [IDE0260](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0260) | none | the page gives no exception the code could show |
| `platform-invoke-outside-native-methods` | [CA1060](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1060) | none | the page gives no exception the code could show |
| `platform-invoke-search-paths-missing` | [CA5392](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca5392) | false positive | `user32.dll`, a Known DLL |
| `platform-invoke-string-marshaling` | [CA2101](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2101) | none | the page gives no exception the code could show |
| `primary-constructor-preferred` | [IDE0290](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0290) | none | the page gives no exception the code could show |
| `private-field-never-used` | [CA1823](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1823) | taste | a judgement the code does not show |
| `process-info-via-environment` | [CA1837](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1837) | taste | a judgement the code does not show |
| `process-info-via-environment` | [CA1839](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1839) | taste | a judgement the code does not show |
| `process-info-via-environment` | [CA1840](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1840) | taste | a judgement the code does not show |
| `property-expression-body` | [IDE0025](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0025) | none | the page gives no exception the code could show |
| `property-name-matches-get-method` | [CA1721](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1721) | false positive | the `Get` method is `[Obsolete]` |
| `property-pattern-simplifiable` | [IDE0170](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0170) | none | the page gives no exception the code could show |
| `protected-member-in-sealed-type` | [CA1047](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1047) | none | the page gives no exception the code could show |
| `public-argument-not-validated` | [CA1062](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1062) | taste | a judgement the code does not show |
| `public-type-could-be-internal` | [CA1515](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1515) | taste | a judgement the code does not show |
| `public-type-in-global-namespace` | [CA1050](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1050) | taste | a judgement the code does not show |
| `range-indexer-instead-of-as-span` | [CA1831](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1831) | taste | a judgement the code does not show |
| `range-indexer-instead-of-as-span` | [CA1832](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1832) | taste | a judgement the code does not show |
| `range-indexer-instead-of-as-span` | [CA1833](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1833) | taste | a judgement the code does not show |
| `range-indexer-instead-of-as-span` | [CA1846](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1846) | taste | a judgement the code does not show |
| `range-operator-preferred` | [IDE0057](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0057) | none | the page gives no exception the code could show |
| `redundant-boolean-comparison` | [IDE0100](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0100) | none | the page gives no exception the code could show |
| `redundant-lambda` | [IDE0200](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0200) | none | the page gives no exception the code could show |
| `redundant-length-argument` | [CA1514](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1514) | taste | a judgement the code does not show |
| `redundant-nullable-directive` | [IDE0240](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0240) | none | the page gives no exception the code could show |
| `reference-equals-null` | [IDE0041](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0041) | none | the page gives no exception the code could show |
| `reference-equals-on-value-type` | [CA2013](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2013) | taste | a judgement the code does not show |
| `reference-parameter-on-visible-method` | [CA1045](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1045) | covered | `Try` pattern |
| `regex-is-match-before-match` | [CA2028](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2028) | would hide a bug | the same match run twice on purpose |
| `regex-single-use-allocation` | [CA1874](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1874) | taste | a judgement the code does not show |
| `regex-single-use-allocation` | [CA1875](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1875) | taste | a judgement the code does not show |
| `search-values-not-cached` | [CA1870](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1870) | covered | five values or fewer |
| `serialization-attribute-missing` | [CA2237](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2237) | covered | the base class is not serializable |
| `settable-collection-property` | [CA2227](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2227) | covered | read-only, array and immutable collection properties |
| `simple-property-accessor` | [IDE0360](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0360) | none | the page gives no exception the code could show |
| `simple-using-statement` | [IDE0063](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0063) | none | the page gives no exception the code could show |
| `simplifiable-default-expression` | [IDE0034](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0034) | none | the page gives no exception the code could show |
| `single-character-string-argument` | [CA1834](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1834) | taste | a judgement the code does not show |
| `single-character-string-argument` | [CA1847](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1847) | false positive | `string.Contains` in an `IQueryable` expression tree |
| `single-character-string-argument` | [CA1865](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1865) | taste | a judgement the code does not show |
| `single-character-string-argument` | [CA1866](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1866) | taste | a judgement the code does not show |
| `single-character-string-argument` | [CA1867](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1867) | taste | a judgement the code does not show |
| `span-based-string-concat` | [CA1845](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1845) | none | the page gives no exception the code could show |
| `span-clear-instead-of-fill` | [CA1855](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1855) | taste | a judgement the code does not show |
| `span-compared-to-null` | [CA2265](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2265) | would hide a bug | a span compared to the empty span through `null` |
| `span-instead-of-readonly-span` | [CA1517](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1517) | taste | a judgement the code does not show |
| `static-anonymous-function` | [IDE0320](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0320) | none | the page gives no exception the code could show |
| `static-field-initialized-in-static-constructor` | [CA1810](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1810) | taste | a judgement the code does not show |
| `static-field-initialized-in-static-constructor` | [CA2207](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2207) | none | the page gives no exception the code could show |
| `static-hash-data` | [CA1850](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1850) | taste | a judgement the code does not show |
| `static-holder-type-not-static` | [CA1052](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1052) | covered | abstract class, or class with a base class |
| `static-local-function` | [IDE0062](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0062) | none | the page gives no exception the code could show |
| `static-member-on-generic-type` | [CA1000](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1000) | none | the page gives no exception the code could show |
| `static-readonly-constant-field` | [CA1802](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1802) | taste | a judgement the code does not show |
| `stream-memory-overload-missing` | [CA1835](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1835) | taste | a judgement the code does not show |
| `stream-memory-overload-missing` | [CA1844](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1844) | taste | a judgement the code does not show |
| `stream-read-result-ignored` | [CA2022](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2022) | none | the page gives no exception the code could show |
| `string-builder-parameter-in-native-call` | [CA1838](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1838) | taste | a judgement the code does not show |
| `string-builder-typed-overload` | [CA1830](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1830) | taste | a judgement the code does not show |
| `string-compare-equality` | [CA2251](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2251) | taste | a judgement the code does not show |
| `string-comparison-kind` | [CA1307](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1307) | taste | a judgement the code does not show |
| `string-comparison-kind` | [CA1309](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1309) | taste | a judgement the code does not show |
| `string-format-without-provider` | [CA1305](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1305) | covered | `ToString` of `Guid`, `bool`, `char` |
| `string-search-without-comparison` | [CA1310](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1310) | taste | a judgement the code does not show |
| `struct-or-member-could-be-readonly` | [IDE0250](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0250) | none | the page gives no exception the code could show |
| `struct-or-member-could-be-readonly` | [IDE0251](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0251) | none | the page gives no exception the code could show |
| `struct-without-equals` | [CA1815](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1815) | taste | a judgement the code does not show |
| `switch-expression-preferred` | [IDE0066](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0066) | none | the page gives no exception the code could show |
| `switch-missing-enum-cases` | [IDE0010](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0010) | none | the page gives no exception the code could show |
| `switch-missing-enum-cases` | [IDE0072](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0072) | none | the page gives no exception the code could show |
| `symbol-and-member-assigned-in-one-statement` | [CA2246](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2246) | none | the page gives no exception the code could show |
| `sync-call-in-async-method` | [CA1849](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1849) | covered | `Result` after `IsCompleted` |
| `system-threading-lock-preferred` | [IDE0330](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0330) | none | the page gives no exception the code could show |
| `target-typed-new` | [IDE0090](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0090) | none | the page gives no exception the code could show |
| `task-delay-not-cancelled-after-when-any` | [CA2027](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2027) | would hide a bug | a delay meant to outlive the `WhenAny` |
| `task-scheduler-not-specified` | [CA2008](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2008) | taste | a judgement the code does not show |
| `throw-expression-preferred` | [IDE0016](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0016) | none | the page gives no exception the code could show |
| `throw-if-null-value-type-argument` | [CA1871](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1871) | taste | a judgement the code does not show |
| `throw-if-null-value-type-argument` | [CA2264](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2264) | taste | a judgement the code does not show |
| `top-level-statements-preferred` | [IDE0210](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0210) | none | the page gives no exception the code could show |
| `tuple-swap-preferred` | [IDE0180](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0180) | none | the page gives no exception the code could show |
| `type-name-matches-namespace` | [CA1724](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1724) | taste | a judgement the code does not show |
| `unbound-generic-in-nameof` | [IDE0340](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0340) | none | the page gives no exception the code could show |
| `uninstantiated-internal-class` | [CA1812](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1812) | covered | created by `Activator` or through a `new()` type argument |
| `unmaintainable-code` | [CA1505](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1505) | taste | a judgement the code does not show |
| `unnecessary-discard` | [IDE0110](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0110) | none | the page gives no exception the code could show |
| `unnecessary-nullable-directive` | [IDE0241](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0241) | none | the page gives no exception the code could show |
| `unsealed-public-attribute` | [CA1813](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1813) | false positive | the attribute has a derived attribute, so it cannot be sealed |
| `unused-expression-value` | [IDE0058](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0058) | none | the page gives no exception the code could show |
| `uri-argument-passed-as-string` | [CA2234](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2234) | taste | a judgement the code does not show |
| `uri-typed-as-string` | [CA1054](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1054) | taste | a judgement the code does not show |
| `uri-typed-as-string` | [CA1055](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1055) | taste | a judgement the code does not show |
| `uri-typed-as-string` | [CA1056](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1056) | taste | a judgement the code does not show |
| `using-outside-namespace` | [IDE0065](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0065) | none | the page gives no exception the code could show |
| `utf8-string-literal` | [IDE0230](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0230) | none | the page gives no exception the code could show |
| `value-task-misuse` | [CA2012](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca2012) | covered | the `ValueTask` is consumed once |
| `var-instead-of-explicit-type` | [IDE0007](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0007) | none | the page gives no exception the code could show |
| `visible-nested-type` | [CA1034](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1034) | false positive | a protected nested class and a nested builder |
| `when-all-or-wait-all-single-task` | [CA1842](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1842) | none | the page gives no exception the code could show |
| `when-all-or-wait-all-single-task` | [CA1843](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1843) | none | the page gives no exception the code could show |
| `where-then-terminal-linq` | [IDE0120](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/style-rules/ide0120) | none | the page gives no exception the code could show |
| `write-only-property` | [CA1044](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1044) | taste | a judgement the code does not show |
| `zero-length-array-allocation` | [CA1825](https://learn.microsoft.com/en-us/dotnet/fundamentals/code-analysis/quality-rules/ca1825) | taste | a judgement the code does not show |

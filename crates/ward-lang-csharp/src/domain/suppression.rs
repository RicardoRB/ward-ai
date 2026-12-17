//! Drops the findings that a `#pragma warning disable` of the user hides, as the C# compiler does.
//! A rule is hidden from the pragma to the `restore` of the same id, or to the end of the file,
//! when the pragma names one of the analyzer ids the rule stands for. A pragma without an id list
//! disables, and a restore without one restores, every warning; a restore of one id ends the
//! region of that id only.

use std::collections::{HashMap, HashSet};
use ward_analysis_api::domain::ir::{SourceUnit, Span, SyntaxNode};
use ward_analysis_api::domain::port::{FindingSuppression, SuppressionDeclared};

/// The analyzer ids that each C# rule stands for: the counterpart ids of the rule catalog in the
/// `dotnet-analyzers`, `dotnet-code-style` and `stylecop` tools.
const IDS: &[(&str, &[&str])] = &[
    ("abstract-class-public-constructor", &["CA1012"]),
    ("access-modifier-declared", &["IDE0040", "SA1400"]),
    ("accessible-field-name-pascal-case", &["SA1307"]),
    ("accessor-expression-body", &["IDE0027"]),
    ("account-shared-access-signature", &["CA5375"]),
    ("action-missing-antiforgery", &["CA3147", "CA5391"]),
    ("action-missing-http-verb", &["CA5395"]),
    ("alias-using-last", &["SA1209"]),
    ("anonymous-member-name-inferrable", &["IDE0037"]),
    ("anonymous-method-delegate", &["SA1130"]),
    ("archive-entry-path-traversal", &["CA5389"]),
    ("argument-exception-message-as-name", &["CA2208"]),
    ("arithmetic-precedence", &["SA1407"]),
    ("array-property", &["CA1819"]),
    ("as-parallel-in-foreach", &["CA1876"]),
    ("assembly-attribute-missing", &["CA1014", "CA1016", "CA1017", "CA1824"]),
    ("async-method-without-await", &["IDE0390", "IDE0391"]),
    ("attribute-argument-without-accessor", &["CA1019"]),
    ("attribute-list-split", &["SA1133"]),
    ("attribute-parentheses", &["SA1411"]),
    ("attribute-string-literal-unparsable", &["CA2243"]),
    ("attribute-usage-missing", &["CA1018"]),
    ("auto-property-preferred", &["IDE0032"]),
    ("await-without-configure-await", &["CA2007"]),
    ("base-class-method-hidden", &["CA1061"]),
    ("base-type-name-suffix", &["CA1710"]),
    ("block-copy-count-in-elements", &["CA2018"]),
    ("block-header-comment", &["SA1108"]),
    ("braces-required", &["IDE0011", "SA1503"]),
    ("cancellation-check-throw-helper", &["CA2250"]),
    ("cancellation-token-not-forwarded", &["CA2016"]),
    ("cancellation-token-not-last", &["CA1068"]),
    ("case-conversion-before-comparison", &["CA1862"]),
    ("cast-or-of-type-incompatible", &["CA2021"]),
    ("certificate-added-to-root-store", &["CA5380"]),
    ("certificate-flows-to-root-store", &["CA5381"]),
    ("certificate-revocation-check-disabled", &["CA5399", "CA5400"]),
    ("coalesce-null-check-statement", &["IDE0270"]),
    ("collection-expression-builder", &["IDE0304", "IDE0305"]),
    ("collection-expression-other", &["IDE0302", "IDE0303", "IDE0306"]),
    ("collection-expression-preferred", &["IDE0300", "IDE0301"]),
    ("collection-initializer-preferred", &["IDE0028"]),
    ("combined-field-declaration", &["SA1132"]),
    ("command-injection", &["CA3006"]),
    ("comparable-operators-missing", &["CA1036"]),
    ("composite-format-preferred", &["CA1863"]),
    ("compound-assignment", &["IDE0054", "IDE0074"]),
    ("concrete-type-preferred", &["CA1859"]),
    ("conditional-boolean-literals", &["IDE0075"]),
    ("conditional-precedence", &["SA1408"]),
    ("configure-await-suppress-throwing-on-task-result", &["CA2261"]),
    ("const-field-name-pascal-case", &["SA1303"]),
    ("constant-array-argument", &["CA1861"]),
    ("constant-expected-attribute-misuse", &["CA1856", "CA1857"]),
    ("constant-on-left-of-comparison", &["SA1131"]),
    ("constructor-expression-body", &["IDE0021"]),
    ("constructor-summary-standard-text", &["SA1642"]),
    ("contains-call-redundant-for-sets", &["CA1868"]),
    ("contains-key-before-add", &["CA1864"]),
    ("contains-key-before-remove", &["CA1853"]),
    ("cookie-missing-secure", &["CA5382", "CA5383"]),
    ("copied-parameter-documentation", &["SA1625"]),
    ("count-async-instead-of-any-async", &["CA1828"]),
    ("count-instead-of-any", &["CA1827"]),
    ("cref-generic-braces", &["SA1654"]),
    ("cref-prefix-in-documentation", &["CA1200"]),
    ("cross-platform-intrinsics-preferred", &["CA1516"]),
    ("culture-sensitive-case-conversion", &["CA1304", "CA1311"]),
    ("dangerous-call-in-deserialization-callback", &["CA5360"]),
    ("dataset-read-xml-in-generated-class", &["CA2361"]),
    ("dataset-read-xml-untrusted-input", &["CA2350", "CA2351"]),
    ("dead-conditional-code", &["CA1508"]),
    ("debug-message-required", &["SA1405", "SA1406"]),
    ("declaration-modifier-order", &["SA1206"]),
    ("deconstructed-variable-declaration", &["IDE0042"]),
    ("default-value-type-constructor", &["SA1129"]),
    ("delegate-parentheses", &["SA1410"]),
    ("destructor-summary-standard-text", &["SA1643"]),
    ("dictionary-keys-contains", &["CA1841"]),
    ("dictionary-try-get-value-preferred", &["CA1854"]),
    ("discouraged-base-type", &["CA1058"]),
    ("disposable-field-not-disposed", &["CA2213"]),
    ("disposable-field-owner-not-disposable", &["CA1001"]),
    ("disposable-lost-before-dispose", &["CA2000"]),
    ("disposable-passed-to-unawaited-task", &["CA2025"]),
    ("disposable-type-without-finalizer", &["CA2216"]),
    ("dispose-pattern-incomplete", &["CA1063"]),
    ("dispose-without-base-call", &["CA2215"]),
    ("dispose-without-suppress-finalize", &["CA1816"]),
    ("disposed-guard-throw-helper", &["CA1513"]),
    ("documentation-blank-line", &["SA1644"]),
    ("documentation-default-summary", &["SA1608"]),
    ("documentation-slashes-in-code", &["SA1626"]),
    ("documentation-summary-required", &["SA1604", "SA1605"]),
    ("documentation-summary-text-required", &["SA1606", "SA1607"]),
    ("documentation-text-capital-start", &["SA1628"]),
    ("documentation-text-letter-share", &["SA1631"]),
    ("documentation-text-minimum-length", &["SA1632"]),
    ("documentation-text-not-empty", &["SA1627"]),
    ("documentation-text-period-end", &["SA1629"]),
    ("documentation-text-whitespace", &["SA1630"]),
    ("documentation-valid-xml", &["SA1603"]),
    ("dsa-signature-algorithm", &["CA5384"]),
    ("duplicate-enum-value", &["CA1069"]),
    ("duplicate-indexed-element-initialization", &["CA2244"]),
    ("dynamic-interface-castable-implementation", &["CA2256", "CA2257"]),
    ("element-documentation-required", &["SA1600"]),
    ("empty-finalizer-body", &["CA1821"]),
    ("empty-interface", &["CA1040"]),
    ("empty-single-line-comment", &["SA1120"]),
    ("empty-string-comparison", &["CA1820"]),
    ("empty-string-guard-throw-helper", &["CA1511"]),
    ("encryptor-iv-mismatch", &["CA5401", "CA5402"]),
    ("end-of-stream-in-async-method", &["CA2024"]),
    ("enum-flags-attribute-missing", &["CA1027"]),
    ("enum-flags-attribute-unjustified", &["CA2217"]),
    ("enum-generic-overload", &["CA2263"]),
    ("enum-member-documentation-required", &["SA1602"]),
    ("enum-member-prefixed-with-type-name", &["CA1712"]),
    ("enum-reserved-member", &["CA1700"]),
    ("enum-underlying-type-not-int", &["CA1028"]),
    ("enum-without-zero-value", &["CA1008"]),
    ("equality-operator-missing-on-value-type", &["CA2231"]),
    ("equality-operator-on-reference-type", &["CA1046"]),
    ("equals-without-get-hash-code", &["CA2218"]),
    ("equatable-and-equals-mismatch", &["CA1066", "CA1067"]),
    ("event-accessor-order", &["SA1213"]),
    ("event-before-after-prefix", &["CA1713"]),
    ("exception-in-unexpected-member", &["CA1065"]),
    ("exception-standard-constructors-missing", &["CA1032"]),
    ("exception-type-not-public", &["CA1064"]),
    ("excessive-class-coupling", &["CA1506"]),
    ("excessive-generic-type-parameters", &["CA1005"]),
    ("excessive-inheritance-depth", &["CA1501"]),
    ("expensive-logging-argument", &["CA1873"]),
    ("explicit-interface-without-visible-alternative", &["CA1033"]),
    ("explicit-tuple-name", &["IDE0033"]),
    ("extern-alias-name-lower-case", &["SA1301"]),
    ("field-could-be-readonly", &["IDE0044"]),
    ("field-initialized-to-default", &["CA1805"]),
    ("field-name-camel-case", &["SA1306"]),
    ("field-name-prefix", &["SA1308"]),
    ("field-name-underscore", &["SA1310"]),
    ("field-not-private", &["SA1401"]),
    ("field-underscore-prefix", &["SA1309"]),
    ("file-header-company-required", &["SA1640"]),
    ("file-header-copyright-element", &["SA1634"]),
    ("file-header-copyright-text-required", &["SA1635"]),
    ("file-header-file-attribute-required", &["SA1637"]),
    ("file-header-file-name-match", &["SA1638"]),
    ("file-header-missing", &["IDE0073"]),
    ("file-header-required", &["SA1633"]),
    ("file-header-summary-required", &["SA1639"]),
    ("file-name-first-type", &["SA1649"]),
    ("file-program-directive-whitespace", &["CA2267"]),
    ("file-program-shebang-missing", &["CA2266"]),
    ("file-scoped-namespace", &["IDE0161"]),
    ("format-argument-count-mismatch", &["CA2017", "CA2241"]),
    ("general-exception-catch", &["CA1031"]),
    ("generic-list-exposed", &["CA1002"]),
    ("generic-math-interface-implementation", &["CA2260"]),
    ("global-suppress-message-invalid", &["IDE0076", "IDE0077"]),
    ("hard-coded-certificate", &["CA5403"]),
    ("hard-coded-encryption-key", &["CA5390"]),
    ("hard-coded-security-protocol", &["CA5386"]),
    ("hard-coded-ssl-protocols", &["CA5398"]),
    ("has-flag-wrong-enum-argument", &["CA2248"]),
    ("hash-code-combine-preferred", &["IDE0070"]),
    ("header-checking-disabled", &["CA5365"]),
    ("hex-string-conversion", &["CA1872"]),
    ("hidden-explicit-cast", &["IDE0220"]),
    ("hidden-explicit-cast-in-source", &["IDE0221"]),
    ("html-injection", &["CA3002"]),
    ("identifier-contains-type-name", &["CA1720"]),
    ("identifier-incorrect-suffix", &["CA1711"]),
    ("identifier-latin-letters", &["SA1317"]),
    ("identifier-matches-keyword", &["CA1716"]),
    ("identifier-underscore", &["CA1707"]),
    ("identifiers-differ-by-case-only", &["CA1708"]),
    ("if-else-assignment-conditional", &["IDE0045"]),
    ("if-else-return-conditional", &["IDE0046"]),
    ("ignored-method-result", &["CA1806"]),
    ("immutable-collection-converted-again", &["CA2009"]),
    ("implicitly-typed-lambda", &["IDE0350"]),
    ("include-documentation-attributes", &["SA1647"]),
    ("index-from-end", &["IDE0056"]),
    ("index-of-contains-comparison", &["CA2249"]),
    ("index-of-zero-comparison", &["CA1858"]),
    ("indexer-argument-type", &["CA1043"]),
    ("indexer-expression-body", &["IDE0026"]),
    ("information-disclosure-flow", &["CA3004"]),
    ("inheritdoc-without-inheritance", &["SA1648"]),
    ("inline-out-variable", &["IDE0018"]),
    ("insecure-cookie", &["CA5396"]),
    ("insecure-random", &["CA5394"]),
    ("insecure-xml-processing", &["CA3077"]),
    ("interface-name-prefix", &["CA1715", "SA1302"]),
    ("int-ptr-operator-behavior-change", &["CA2020"]),
    ("internal-type-not-sealed", &["CA1852"]),
    ("interpolation-to-string", &["IDE0071"]),
    ("invalid-format-string", &["IDE0043"]),
    ("javascript-serializer-type-resolver", &["CA2321", "CA2322"]),
    ("json-element-parse-preferred", &["CA2026"]),
    ("json-serializer-options-allocation", &["CA1869"]),
    ("kdf-iteration-count-from-flow", &["CA5388"]),
    ("labeled-jump-statement", &["IDE0410"]),
    ("lambda-expression-body", &["IDE0053"]),
    ("ldap-injection", &["CA3005"]),
    ("linq-call-replaceable-by-property", &["CA1826", "CA1829", "CA1836", "CA1860"]),
    ("linq-type-check-and-cast", &["IDE0121"]),
    ("literal-argument-name", &["CA1507", "IDE0280"]),
    ("literal-as-localized-argument", &["CA1303"]),
    ("literal-suffix-notation", &["SA1139"]),
    ("local-function-instead-of-lambda", &["IDE0039"]),
    ("local-name-camel-case", &["SA1312"]),
    ("lock-on-weak-identity", &["CA2002"]),
    ("logger-message-delegate-preferred", &["CA1848"]),
    ("logging-placeholder-name-pascal-case", &["CA1727"]),
    ("logging-template-malformed", &["CA2023", "CA2253"]),
    ("logging-template-not-static", &["CA2254"]),
    ("lowercase-normalization", &["CA1308"]),
    ("max-response-headers-length", &["CA2262"]),
    ("member-access-order", &["SA1202"]),
    ("member-access-this-qualification", &["IDE0009"]),
    ("member-could-be-static", &["CA1822"]),
    ("member-kind-order", &["SA1201", "SA1203"]),
    ("memory-manager-finalizer", &["CA2015"]),
    ("method-complexity", &["CA1502"]),
    ("method-expression-body", &["IDE0022", "IDE0023", "IDE0024", "IDE0061"]),
    ("method-should-be-event", &["CA1030"]),
    ("method-should-be-property", &["CA1024"]),
    ("modifiers-out-of-order", &["IDE0036"]),
    ("module-initializer-attribute", &["CA2255"]),
    ("multidimensional-array", &["CA1814"]),
    ("multiline-trailing-comma", &["SA1413"]),
    ("multiple-enumeration", &["CA1851"]),
    ("mutable-static-field-visible", &["CA2211"]),
    ("namespace-does-not-match-folder", &["IDE0130"]),
    ("nan-equality-comparison", &["CA2242"]),
    ("negated-pattern-check", &["IDE0083"]),
    ("non-generic-collection-type", &["CA1010"]),
    ("non-generic-event-handler-delegate", &["CA1003"]),
    ("non-serializable-field", &["CA2235"]),
    ("null-coalescing-expression", &["IDE0029", "IDE0030"]),
    ("null-guard-throw-helper", &["CA1510"]),
    ("null-propagation", &["IDE0031"]),
    ("nullable-shorthand", &["SA1125"]),
    ("object-initializer", &["IDE0017"]),
    ("object-type-check", &["IDE0150"]),
    ("obsolete-key-derivation", &["CA5373"]),
    ("obsolete-without-message", &["CA1041"]),
    ("one-class-per-file", &["SA1402"]),
    ("one-namespace-per-file", &["SA1403"]),
    ("operator-equals-without-equals", &["CA2224"]),
    ("operator-overload-without-named-alternate", &["CA2225"]),
    ("or-pattern-equality-chain", &["IDE0078"]),
    ("out-of-range-guard-throw-helper", &["CA1512"]),
    ("out-parameter", &["CA1021"]),
    ("overridable-call-in-constructor", &["CA2214"]),
    ("parameter-documentation-name-required", &["SA1613"]),
    ("parameter-documentation-order", &["SA1612"]),
    ("parameter-documentation-required", &["SA1611"]),
    ("parameter-documentation-text-required", &["SA1614"]),
    ("parameter-name-camel-case", &["SA1313"]),
    ("parameter-name-differs-from-base", &["CA1725"]),
    ("parentheses-precedence", &["IDE0048"]),
    ("parentheses-unnecessary", &["IDE0047"]),
    ("partial-element-access", &["SA1205"]),
    ("partial-element-documentation-required", &["SA1601"]),
    ("partial-summary-single", &["SA1653"]),
    ("path-combine-overload-preferred", &["CA1877"]),
    ("path-injection", &["CA3003"]),
    ("pattern-matching-over-as-or-is-check", &["IDE0019", "IDE0020", "IDE0260"]),
    ("placeholder-documentation-element", &["SA1651"]),
    ("platform-invoke-outside-native-methods", &["CA1060"]),
    ("platform-invoke-search-paths-missing", &["CA5392"]),
    ("platform-invoke-string-marshaling", &["CA2101"]),
    ("prefer-predefined-type", &["SA1121"]),
    ("primary-constructor-preferred", &["IDE0290"]),
    ("private-field-never-used", &["CA1823"]),
    ("process-corrupted-state-exceptions", &["CA2153"]),
    ("process-info-via-environment", &["CA1837", "CA1839", "CA1840"]),
    ("property-accessor-order", &["SA1212"]),
    ("property-assigns-itself", &["CA2011"]),
    ("property-expression-body", &["IDE0025"]),
    ("property-name-matches-get-method", &["CA1721"]),
    ("property-pattern-simplifiable", &["IDE0170"]),
    ("property-summary-accessors", &["SA1623"]),
    ("property-summary-restricted-accessor", &["SA1624"]),
    ("property-value-documentation-required", &["SA1609"]),
    ("property-value-text-required", &["SA1610"]),
    ("protected-internal-order", &["SA1207"]),
    ("protected-member-in-sealed-type", &["CA1047"]),
    ("public-argument-not-validated", &["CA1062"]),
    ("public-type-could-be-internal", &["CA1515"]),
    ("public-type-in-global-namespace", &["CA1050"]),
    ("range-indexer-instead-of-as-span", &["CA1831", "CA1832", "CA1833", "CA1846"]),
    ("range-operator-preferred", &["IDE0057"]),
    ("readonly-field-name-pascal-case", &["SA1304"]),
    ("readonly-field-order", &["SA1214"]),
    ("redundant-boolean-comparison", &["IDE0100"]),
    ("redundant-lambda", &["IDE0200"]),
    ("redundant-length-argument", &["CA1514"]),
    ("redundant-nullable-directive", &["IDE0240"]),
    ("redundant-parentheses", &["SA1119"]),
    ("reference-cycle-in-deserialized-graph", &["CA5362"]),
    ("reference-equals-null", &["IDE0041"]),
    ("reference-equals-on-value-type", &["CA2013"]),
    ("reference-parameter-on-visible-method", &["CA1045"]),
    ("regex-injection", &["CA3012"]),
    ("regex-is-match-before-match", &["CA2028"]),
    ("regex-single-use-allocation", &["CA1874", "CA1875"]),
    ("region-directive", &["SA1109", "SA1123", "SA1124"]),
    ("request-validation-disabled", &["CA5363"]),
    ("reserved-exception-type", &["CA2201"]),
    ("rethrow-caught-variable", &["CA2200"]),
    ("return-documentation-required", &["SA1615"]),
    ("return-documentation-text-required", &["SA1616"]),
    ("schannel-strong-crypto-disabled", &["CA5361"]),
    ("sealed-method-for-private-interface", &["CA2119"]),
    ("search-values-not-cached", &["CA1870"]),
    ("security-protocol-selection-disabled", &["CA5378"]),
    ("self-assigned-member", &["CA2245"]),
    ("serialization-attribute-missing", &["CA2237"]),
    ("serialized-type-with-pointer-field", &["CA5367"]),
    ("settable-collection-property", &["CA2227"]),
    ("shared-access-signature-over-http", &["CA5376"]),
    ("shared-access-signature-without-policy", &["CA5377"]),
    ("simple-property-accessor", &["IDE0360"]),
    ("simple-using-statement", &["IDE0063"]),
    ("simplifiable-default-expression", &["IDE0034"]),
    ("single-character-string-argument", &["CA1834", "CA1847", "CA1865", "CA1866", "CA1867"]),
    ("single-line-comment-spacing", &["SA1005"]),
    ("span-based-string-concat", &["CA1845"]),
    ("span-clear-instead-of-fill", &["CA1855"]),
    ("span-compared-to-null", &["CA2265"]),
    ("span-instead-of-readonly-span", &["CA1517"]),
    ("sql-injection", &["CA2100", "CA3001"]),
    ("stackalloc-in-loop", &["CA2014"]),
    ("static-anonymous-function", &["IDE0320"]),
    ("static-field-initialized-in-static-constructor", &["CA1810", "CA2207"]),
    ("static-hash-data", &["CA1850"]),
    ("static-holder-type-not-static", &["CA1052"]),
    ("static-local-function", &["IDE0062"]),
    ("static-member-on-generic-type", &["CA1000"]),
    ("static-member-order", &["SA1204"]),
    ("static-readonly-constant-field", &["CA1802"]),
    ("static-readonly-field-name-pascal-case", &["SA1311"]),
    ("static-using-before-namespace", &["SA1216"]),
    ("stray-semicolon-statement", &["SA1106"]),
    ("stream-memory-overload-missing", &["CA1835", "CA1844"]),
    ("stream-read-result-ignored", &["CA2022"]),
    ("string-builder-parameter-in-native-call", &["CA1838"]),
    ("string-builder-typed-overload", &["CA1830"]),
    ("string-comparison-kind", &["CA1307", "CA1309"]),
    ("string-compare-equality", &["CA2251"]),
    ("string-empty-literal", &["SA1122"]),
    ("string-format-without-provider", &["CA1305"]),
    ("string-search-without-comparison", &["CA1310"]),
    ("struct-or-member-could-be-readonly", &["IDE0250", "IDE0251"]),
    ("struct-without-equals", &["CA1815"]),
    ("suppression-justification", &["SA1404"]),
    ("switch-expression-preferred", &["IDE0066"]),
    ("switch-missing-enum-cases", &["IDE0010", "IDE0072"]),
    ("symbol-and-member-assigned-in-one-statement", &["CA2246"]),
    ("sync-call-in-async-method", &["CA1849"]),
    ("system-threading-lock-preferred", &["IDE0330"]),
    ("system-using-first", &["SA1208"]),
    ("target-typed-new", &["IDE0090"]),
    ("task-completion-source-options", &["CA2247"]),
    ("task-delay-not-cancelled-after-when-any", &["CA2027"]),
    ("task-scheduler-not-specified", &["CA2008"]),
    ("thread-static-initializer", &["CA2019"]),
    ("thread-static-instance-field", &["CA2259"]),
    ("throw-expression-preferred", &["IDE0016"]),
    ("throw-if-null-value-type-argument", &["CA1871", "CA2264"]),
    ("throw-in-finally", &["CA2219"]),
    ("tls-verification-disabled", &["CA5359"]),
    ("token-validation-disabled", &["CA5404"]),
    ("token-validator-always-true", &["CA5405"]),
    ("top-level-statements-preferred", &["IDE0210"]),
    ("tuple-element-name-pascal-case", &["SA1316"]),
    ("tuple-element-names-required", &["SA1414"]),
    ("tuple-swap-preferred", &["IDE0180"]),
    ("tuple-syntax", &["SA1141"]),
    ("type-name-matches-namespace", &["CA1724"]),
    ("type-name-pascal-case", &["SA1300"]),
    ("type-parameter-documentation-name-required", &["SA1621"]),
    ("type-parameter-documentation-order", &["SA1620"]),
    ("type-parameter-documentation-required", &["SA1618", "SA1619"]),
    ("type-parameter-documentation-text-required", &["SA1622"]),
    ("type-parameter-name-prefix", &["SA1314"]),
    ("unbound-generic-in-nameof", &["IDE0340"]),
    ("uninstantiated-internal-class", &["CA1812"]),
    ("unmaintainable-code", &["CA1505"]),
    ("unnecessary-discard", &["IDE0110"]),
    ("unnecessary-nullable-directive", &["IDE0241"]),
    ("unsafe-dataset-in-deserialized-graph", &["CA2354", "CA2355", "CA2356"]),
    ("unsafe-dataset-in-serializable-type", &["CA2352", "CA2353", "CA2362"]),
    ("unsafe-dll-search-path", &["CA5393"]),
    ("unsafe-reflection", &["CA3011"]),
    ("unsealed-public-attribute", &["CA1813"]),
    ("untrusted-deserialization", &["CA2300", "CA2301", "CA2302", "CA2305", "CA2310", "CA2311", "CA2312", "CA2315", "CA2326", "CA2327", "CA2328", "CA2329", "CA2330"]),
    ("untrusted-redirect", &["CA3007"]),
    ("unused-expression-value", &["IDE0058"]),
    ("uri-argument-passed-as-string", &["CA2234"]),
    ("uri-typed-as-string", &["CA1054", "CA1055", "CA1056"]),
    ("using-alias-alphabetical", &["SA1211"]),
    ("using-namespace-alphabetical", &["SA1210"]),
    ("using-outside-namespace", &["IDE0065", "SA1200"]),
    ("using-static-alphabetical", &["SA1217"]),
    ("utf8-string-literal", &["IDE0230"]),
    ("value-task-misuse", &["CA2012"]),
    ("var-instead-of-explicit-type", &["IDE0007"]),
    ("view-state-user-key-missing", &["CA5368"]),
    ("virtual-event-field", &["CA1070"]),
    ("visible-instance-field", &["CA1051"]),
    ("visible-nested-type", &["CA1034"]),
    ("visible-platform-invoke", &["CA1401"]),
    ("void-return-documented", &["SA1617"]),
    ("weak-cipher", &["CA5351", "CA5358"]),
    ("weak-hash", &["CA5350"]),
    ("weak-key-size", &["CA5385"]),
    ("weak-pbkdf2-hash", &["CA5379"]),
    ("weak-pbkdf2-iterations", &["CA5387"]),
    ("weak-tls-protocol", &["CA5364", "CA5397"]),
    ("when-all-or-wait-all-single-task", &["CA1842", "CA1843"]),
    ("where-then-terminal-linq", &["IDE0120"]),
    ("write-only-property", &["CA1044"]),
    ("xaml-injection", &["CA3010"]),
    ("xml-external-entities", &["CA3075"]),
    ("xml-injection", &["CA3009"]),
    ("xml-parsed-without-xml-reader", &["CA5366", "CA5369", "CA5372"]),
    ("xml-schema-added-by-url", &["CA3061"]),
    ("xml-schema-read-without-xml-reader", &["CA5371"]),
    ("xml-validating-reader-without-xml-reader", &["CA5370"]),
    ("xpath-injection", &["CA3008"]),
    ("xsl-transform-usage", &["CA5374"]),
    ("xslt-script-enabled", &["CA3076"]),
    ("zero-length-array-allocation", &["CA1825"]),
];

/// The analyzer ids of a rule, empty for a rule that follows none.
#[must_use]
pub fn analyzer_ids(rule_id: &str) -> &'static [&'static str] {
    rule_id
        .strip_prefix("ward:csharp/")
        .and_then(|name| IDS.iter().find(|(rule, _)| *rule == name))
        .map_or(&[], |(_, ids)| ids)
}

/// One pragma: where it starts (in UTF-16 units, as Java's matcher counts), whether it disables,
/// and its ids (empty means all warnings).
struct Event {
    offset: usize,
    disable: bool,
    ids: HashSet<String>,
}

/// The `#pragma warning` suppressions of C# files.
#[derive(Debug, Default, Clone, Copy)]
pub struct CSharpSuppression;

impl FindingSuppression for CSharpSuppression {
    fn read(&self, unit: &SourceUnit, _tree: &SyntaxNode) -> Box<dyn SuppressionDeclared> {
        Box::new(Pragmas(events(unit.text())))
    }
}

struct Pragmas(Vec<Event>);

impl SuppressionDeclared for Pragmas {
    fn hides(&self, rule_id: &str, span: &Span) -> bool {
        let mapped = analyzer_ids(rule_id);
        if mapped.is_empty() {
            return false;
        }
        let mut all = false;
        let mut own: HashMap<&str, bool> = HashMap::new();
        for event in self.0.iter().take_while(|e| e.offset <= span.start_offset()) {
            if event.ids.is_empty() {
                all = event.disable;
                own.clear();
            } else {
                own.extend(event.ids.iter().map(|id| (id.as_str(), event.disable)));
            }
        }
        mapped.iter().any(|id| own.get(id).copied().unwrap_or(all))
    }
}

fn events(text: &str) -> Vec<Event> {
    let mut found = Vec::new();
    let mut offset = 0;
    for line in text.split('\n') {
        if let Some((disable, rest)) = pragma(line.strip_suffix('\r').unwrap_or(line)) {
            found.push(Event {
                offset,
                disable,
                ids: ids(rest),
            });
        }
        offset += line.encode_utf16().count() + 1;
    }
    found
}

/// `#pragma warning disable|restore <rest>` with blanks and tabs between the words.
fn pragma(line: &str) -> Option<(bool, &str)> {
    let blank = |c: char| c == ' ' || c == '\t';
    let rest = line.trim_start_matches(blank).strip_prefix('#')?;
    let rest = rest.trim_start_matches(blank).strip_prefix("pragma")?;
    let word = |rest: &'_ str, w: &str| -> Option<usize> {
        let after = rest.trim_start_matches(blank);
        (after.len() < rest.len() && after.starts_with(w)).then(|| rest.len() - after.len() + w.len())
    };
    let rest = &rest[word(rest, "warning")?..];
    let (disable, size) = match (word(rest, "disable"), word(rest, "restore")) {
        (Some(size), _) => (true, size),
        (_, Some(size)) => (false, size),
        _ => return None,
    };
    let rest = &rest[size..];
    let boundary = rest.chars().next().is_none_or(|c| !c.is_alphanumeric() && c != '_');
    boundary.then_some((disable, rest))
}

/// The comma-separated ids of a pragma, without its comments.
fn ids(list: &str) -> HashSet<String> {
    let mut plain = String::new();
    let mut rest = list;
    while let Some(at) = rest.find('/') {
        plain.push_str(&rest[..at]);
        let tail = &rest[at..];
        if tail.starts_with("//") {
            rest = "";
            break;
        }
        match tail.strip_prefix("/*").and_then(|t| t.find("*/").map(|end| &t[end + 2..])) {
            Some(after) => rest = after,
            None => {
                plain.push('/');
                rest = &tail[1..];
            }
        }
    }
    plain.push_str(rest);
    plain
        .split(',')
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .map(str::to_owned)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn span_at(offset: usize) -> Span {
        Span::new(1, 1, 1, 1, offset, offset).expect("span")
    }

    #[test]
    fn a_pragma_hides_its_rule_until_the_restore_of_its_id() {
        let text = "a\n#pragma warning disable SA1401, SA1133 // why\nb\n  # pragma\twarning restore SA1401\nc";
        let pragmas = Pragmas(events(text));
        let rule = "ward:csharp/field-not-private";
        assert!(!pragmas.hides(rule, &span_at(0)));
        assert!(pragmas.hides(rule, &span_at(49)));
        assert!(!pragmas.hides(rule, &span_at(text.len())));
        assert!(pragmas.hides("ward:csharp/attribute-list-split", &span_at(text.len())));
        assert!(!pragmas.hides("ward:csharp/sql-injection", &span_at(49)));
    }

    #[test]
    fn a_pragma_without_ids_disables_every_warning_and_comments_are_no_ids() {
        let text = "#pragma warning disable /* all */\nx\n#pragma warning disables\n#pragma warning restore";
        let pragmas = Pragmas(events(text));
        assert!(pragmas.hides("ward:csharp/region-directive", &span_at(36)));
        assert!(!pragmas.hides("ward:csharp/region-directive", &span_at(text.len())));
        assert_eq!(events(text).len(), 2);
        assert!(ids("A /* x */, B // C").contains("B"));
    }
}

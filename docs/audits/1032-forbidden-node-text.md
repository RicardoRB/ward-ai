# Audit of #1032: `forbidden-node` rules that match node text

Every rule below reads a regex over the text of a node (`text`, `parent-text`, `scope-text` and the other `*-text` conditions of `forbidden-node`). The contract test `crates/ward-cli/tests/forbidden_node_text_contract.rs` fails for any such rule that is not in `testdata/catalog/forbidden-node-text-allowlist.txt` with a reason, and for any allowlist line whose rule no longer uses text.

## Counts

- JAVASCRIPT: 128
- TYPESCRIPT: 146
- java: 434
- kotlin: 51
- python: 230
- swift: 96
- total: 1085

## Replacement

The `forbidden-node` check has structured syntax-tree conditions (`crates/ward-analysis-engine/src/domain/check/shape.rs`). A `shape` is a pattern over the tree, never over joined text:

- `(kinds item ..)`: a node whose direct code children match the items in order (comments are not children). `..` is a gap of any number of children. `(| a b)` is an alternative, `(^ a)` matches the node or any descendant.
- `kind` or `'token'` matches a node or token kind. `#a|b` matches an identifier-like leaf spelled `a` or `b`, so a string literal `"a"` never matches. `kind/regex/` applies a regex to one token leaf only (the value of an identifier, a number or a string literal), never to a whole node. `@chain` matches a name or a field chain. `$x` captures a token that a later `$x` must repeat. `_` is any node.
- Keys: `shape` (any of), `not-shape`, `not-parent-shape`, `not-previous-shape` (the sibling before the `previous-of` node), `every-ancestor-shape` and `every-ancestor-not-shape` (for the ancestors named by `every-ancestor-kinds`).

Rust (80 rules) and C# (9 rules) are converted: no allowlist line remains for them. Which condition replaces which regex family:

| regex family | replaced by |
|---|---|
| operator between operands (`==`, `&&`, `%`, `<<`) | an operator token child of a binary node, or `comparisonOperator` |
| method or function name (`.unwrap(`, `::new(`) | `#name` on the path or method segment of a call node |
| macro name (`dbg!`, `todo!`) | `#name` on the macro path, followed by `'!'` |
| attribute text (`#[allow(`) | `outerAttribute` with `#allow` inside the attribute path |
| import text (`use a::*`) | `useTree` with `'*'` after `'::'` |
| literal value (`"..."`, hex digits, suffixes) | `KIND/regex/` on one literal token |
| modifier order and presence (C# fields) | `'public'`, `'static'`, `'readonly'` tokens in `member_declaration`, with `every-ancestor-shape` for the visibility of the enclosing types |
| absence of a following token (`(?!.*throw)`) | `not-shape` with `(^ 'throw')` |

Each converted rule's passing fixture holds the violating line once in a comment and once in a string literal. The other languages are not converted yet; their rows stay `pending #1032 conversion`.

#1018 (`ward:java/bshift-wrong-add-priority`) is already the native `shift-of-sum` check and has string-literal cases in its passing fixture. #1021 (`ward:java/co-compareto-results-min-value`) still uses `text` and `scope-text` and is in the allowlist.

## Native checks that run a regex over source or node text

These are outside `forbidden-node` and were not changed. Counted as `JavaRegex::new` call sites per file (185 sites in 129 files); each site needs a reading to say whether the regex sees code text or a name. Most match names, paths or option values, which the issue leaves alone. The files with the most sites:

- `crates/ward-lang-node/src/domain/checks/lint/comments.rs`: 5
- `crates/ward-lang-jvm/src/application/checks/statements.rs`: 4
- `crates/ward-lang-jvm/src/application/checks/typed.rs`: 4
- `crates/ward-lang-jvm/src/domain/checks/kotlin/bugs/statements.rs`: 4
- `crates/ward-lang-node/src/domain/checks/lint/declarations.rs`: 4
- `crates/ward-lang-node/src/domain/checks/style/shell.rs`: 4
- `crates/ward-lang-python/src/application/checks/configured.rs`: 4
- `crates/ward-lang-swift/src/domain/summary.rs`: 4
- `crates/ward-native-gates/src/application/secrets.rs`: 4
- `crates/ward-analysis-engine/src/application/rule/subtypes.rs`: 3
- `crates/ward-analysis-engine/src/domain/check/unreferenced_name.rs`: 3
- `crates/ward-lang-jvm/src/domain/checks/foreach.rs`: 3
- `crates/ward-lang-node/src/domain/checks/lint/typed/void_promises.rs`: 3
- `crates/ward-lang-node/src/domain/checks/style/javadoc_method.rs`: 3
- `crates/ward-lang-node/src/domain/flow/marks.rs`: 3
- `crates/ward-lang-swift/src/domain/checks/conditions.rs`: 3
- `crates/ward-analysis-engine/src/application/rule/generic.rs`: 2
- `crates/ward-analysis-engine/src/domain/check/sources.rs`: 2
- `crates/ward-lang-jvm/src/application/checks/declared_state.rs`: 2
- `crates/ward-lang-jvm/src/application/checks/modifiers.rs`: 2
- `crates/ward-lang-jvm/src/domain/checks/api_usage.rs`: 2
- `crates/ward-lang-jvm/src/domain/checks/branches.rs`: 2
- `crates/ward-lang-jvm/src/domain/checks/classes_more.rs`: 2
- `crates/ward-lang-jvm/src/domain/checks/kotlin/tree.rs`: 2
- `crates/ward-lang-jvm/src/domain/checks/literal_argument.rs`: 2

The full list: `git grep -c 'JavaRegex::new' -- 'crates/*/src/*' ':!*semgrep*'`.

## Rules


### JAVASCRIPT

| rule | node kinds | text regexes | plan |
|---|---|---|---|
| ward:javascript/cookie-broad-scope | singleExpression | `text=^(?:(?:res\|response)\.cookie\|session\|cookieSession)\(.*\b(?:domain:[\"\x27]\.\|path:[\"\x27]/[\"\x2...` | pending #1032 conversion |
| ward:javascript/cookie-missing-http-only | singleExpression | `text=^(?!.*\bhttpOnly:)(?:res\|response)\.cookie\((?:[^,(){}]\|\([^()]*\))+,(?:[^,(){}]\|\([^()]*\))+(?:,\{...` | pending #1032 conversion |
| ward:javascript/cookie-missing-same-site | singleExpression | `text=^(?!.*\bsameSite:)(?:(?:res\|response)\.cookie\((?:[^,(){}]\|\([^()]*\))+,(?:[^,(){}]\|\([^()]*\))+(?:...` | pending #1032 conversion |
| ward:javascript/cookie-missing-secure | singleExpression | `text=^(?!.*\bsecure:)(?:(?:res\|response)\.cookie\((?:[^,(){}]\|\([^()]*\))+,(?:[^,(){}]\|\([^()]*\))+(?:,\...` | pending #1032 conversion |
| ward:javascript/dot-notation | StringLiteral | `text=^(.)[A-Za-z_$][A-Za-z0-9_$]*\1$` | pending #1032 conversion |
| ward:javascript/ecb-mode | singleExpression | `text=^(?:\w+\.)?create(?:Cipher\|Cipheriv\|Decipher\|Decipheriv)\([\"\x27][\w-]*-(?i:ecb)[\"\x27],(?:[^()]\...` | pending #1032 conversion |
| ward:javascript/empty-catch-block | block | `text=^\{\}$` | pending #1032 conversion |
| ward:javascript/for-direction | iterationStatement | `text=^for\((?:var\|let\|const)?(?<v>\w+)(?:=[^;]*)?;\k<v>(?:<\|<=)[^;]*;(?:\k<v>--\|--\k<v>\|\k<v>-=\d+)\)\...` | pending #1032 conversion |
| ward:javascript/hard-coded-secret | propertyAssignment,singleExpression | `text=^secret:[\"\x27][^"\x27$]+[\"\x27]$\|^jwt\.(?:sign\|verify)\(.*,[\"\x27][^"\x27]+[\"\x27](?:,\{[^{}]*\...` | pending #1032 conversion |
| ward:javascript/insecure-cookie | singleExpression | `text=^(?:res\|response)\.cookie\(.*\b(?:secure\|httpOnly):false\b.*\)$\|^(?:session\|cookieSession)\(\{.*\b...` | pending #1032 conversion |
| ward:javascript/insecure-random | variableDeclaration,propertyAssignment,functionDeclaration,methodDefinition,fieldDefinition,singleExpression | `text=(?s)^(?:\w+\s+\|\*\s*)*[\w$.]*(?:(?i:token\|secret\|passw(?:or)?d\|salt\|nonce\|session\|csrf\|uuid)\|...` | pending #1032 conversion |
| ward:javascript/jwt-without-verification | propertyAssignment | `text=^algorithms?:\[?[\"\x27](?i:none)[\"\x27]\]?$` | pending #1032 conversion |
| ward:javascript/missing-frame-protection | program | `text=^(?!.*(?i:x-frame-options\|frame-ancestors\|frameguard\|helmet\())(?=.*\bexpress\(\))` | pending #1032 conversion |
| ward:javascript/need-braces | statement | `text=^(?!\{\|if\()` | pending #1032 conversion |
| ward:javascript/no-access-key | jsxAttribute | `text=^accessKey(?:=\|$)` | pending #1032 conversion |
| ward:javascript/no-accumulating-spread | singleExpression | `text=\.reduce\(\(?([\w$]+),[\w$]+\)?=>[\w$]*\(?\{\.\.\.\1` | pending #1032 conversion |
| ward:javascript/no-adjacent-spaces-in-regex | RegularExpressionLiteral | `text=^/[^/]*  ` | pending #1032 conversion |
| ward:javascript/no-alert | singleExpression | `text=^(window\.)?(alert\|confirm\|prompt)\(` | pending #1032 conversion |
| ward:javascript/no-approximative-numeric-constant | numericLiteral | `text=^(?:2\.(?:718(?:2(?:8(?:1(?:8(?:2(?:8(?:4(?:5(?:9(?:0(?:4(?:5)?)?)?)?)?)?)?)?)?)?)?)?\|7183\|718282\|7...` | pending #1032 conversion |
| ward:javascript/no-array-constructor | singleExpression | `text=^(new)?Array\(\)$\|^(new)?Array\([^,()]*,` | pending #1032 conversion |
| ward:javascript/no-assign-in-expressions | ifStatement,iterationStatement | `text=^(if\|while)\([\w$.]+=[^=>]` | pending #1032 conversion |
| ward:javascript/no-async-promise-executor | singleExpression | `text=^newPromise\(async(\(\|function)` | pending #1032 conversion |
| ward:javascript/no-caller | singleExpression | `text=\.(caller\|callee)$` | pending #1032 conversion |
| ward:javascript/no-case-declarations | variableStatement,classDeclaration,functionDeclaration | `text=^(let\|const\|class\|function\|async)` | pending #1032 conversion |
| ward:javascript/no-compare-neg-zero | singleExpression | `text=-0$` | pending #1032 conversion |
| ward:javascript/no-constant-condition | ifStatement,iterationStatement,singleExpression | `text=^(if\((true\|false\|null\|\d+\|"[^"]*"\|\x27[^\x27]*\x27)\)\|while\((false\|null\|\d+\|"[^"]*"\|\x27[^...` | pending #1032 conversion |
| ward:javascript/no-control-regex | RegularExpressionLiteral | `text=\\x[01][0-9a-fA-F]\|\\u00[01][0-9a-fA-F]` | pending #1032 conversion |
| ward:javascript/no-dangerously-set-inner-html | jsxAttribute | `text=^dangerouslySetInnerHTML(?:=\|$)` | pending #1032 conversion |
| ward:javascript/no-default-export | exportStatement | `text=^exportdefault` | pending #1032 conversion |
| ward:javascript/no-delete | singleExpression | `text=^delete` | pending #1032 conversion |
| ward:javascript/no-delete-var | singleExpression | `text=^delete[\w$]+$` | pending #1032 conversion |
| ward:javascript/no-distracting-elements | jsxOpeningElement,jsxSelfClosingElement | `text=^<(?:blink\|marquee)(?:[>/]\|[\w-]+=)` | pending #1032 conversion |
| ward:javascript/no-div-regex | RegularExpressionLiteral | `text=^/=` | pending #1032 conversion |
| ward:javascript/no-document-cookie | singleExpression | `text=^(window\.)?document\.cookie$` | pending #1032 conversion |
| ward:javascript/no-empty-character-class | RegularExpressionLiteral | `text=(?<!\\)\[\]` | pending #1032 conversion |
| ward:javascript/no-empty-pattern | objectLiteral,arrayLiteral | `text=^(\{\}\|\[\])$` | pending #1032 conversion |
| ward:javascript/no-empty-static-block | classElement | `text=^static\{\}$` | pending #1032 conversion |
| ward:javascript/no-eval | singleExpression | `text=^(window\.)?eval\(` | pending #1032 conversion |
| ward:javascript/no-extend-native | singleExpression | `text=^(Object\|Array\|String\|Number\|Boolean\|Function\|Date\|RegExp\|Symbol\|Map\|Set\|Promise)\.prototype\.` | pending #1032 conversion |
| ward:javascript/no-extra-boolean-cast | singleExpression | `text=^!!` | pending #1032 conversion |
| ward:javascript/no-flat-map-identity | singleExpression | `text=\.flatMap\(\s*(\w+)\s*=>\s*\1\s*\)` | pending #1032 conversion |
| ward:javascript/no-focused-tests | singleExpression | `text=^((describe\|it\|test)\.only\|f(describe\|it\|test))\(` | pending #1032 conversion |
| ward:javascript/no-for-each | singleExpression | `text=^[\w$.]+\.forEach\(` | pending #1032 conversion |
| ward:javascript/no-for-in | iterationStatement | `text=^for` | pending #1032 conversion |
| ward:javascript/no-global-assign | singleExpression | `text=^(undefined\|NaN\|Infinity\|Object\|Array\|String\|Number\|Boolean\|Math\|JSON\|Date\|Symbol\|Promise\...` | pending #1032 conversion |
| ward:javascript/no-global-eval | singleExpression | `text=^eval\(` | pending #1032 conversion |
| ward:javascript/no-global-is-finite | singleExpression | `text=^(window\.)?isFinite\(` | pending #1032 conversion |
| ward:javascript/no-global-is-nan | singleExpression | `text=^(window\.)?isNaN\(` | pending #1032 conversion |
| ward:javascript/no-implied-eval | singleExpression | `text=^(window\.\|globalThis\.)?(setTimeout\|setInterval\|setImmediate)\(("\|\x27\|\x60)` | pending #1032 conversion |
| ward:javascript/no-invalid-builtin-instantiation | singleExpression | `text=^new(Symbol\|BigInt)\([^)]*\)$` | pending #1032 conversion |
| ward:javascript/no-iterator | singleExpression | `text=\.__iterator__$` | pending #1032 conversion |
| ward:javascript/no-jsx-namespace | jsxElementName | `text=:` | pending #1032 conversion |
| ward:javascript/no-misrefactored-shorthand-assign | singleExpression | `text=^([\w$.]+)(\+\|-\|\*\|/\|%\|&\|\\|\|\^\|<<\|>>)=\1\2` | pending #1032 conversion |
| ward:javascript/no-namespace-import | importStatement | `text=^import\*as` | pending #1032 conversion |
| ward:javascript/no-new-func | singleExpression | `text=^(new)?Function\(` | pending #1032 conversion |
| ward:javascript/no-new-native-nonconstructor | singleExpression | `text=^new(Symbol\|BigInt)\(` | pending #1032 conversion |
| ward:javascript/no-new-wrappers | singleExpression | `text=^new(String\|Number\|Boolean)\(` | pending #1032 conversion |
| ward:javascript/no-obj-calls | singleExpression | `text=^(Math\|JSON\|Reflect\|Atomics)\(` | pending #1032 conversion |
| ward:javascript/no-obsolete-tags | jsxElementName | `text=^(?:acronym\|applet\|basefont\|bgsound\|big\|blink\|center\|dir\|font\|frame\|frameset\|isindex\|keyge...` | pending #1032 conversion |
| ward:javascript/no-process-env | singleExpression | `text=^process\.env(\.\|\[)` | pending #1032 conversion |
| ward:javascript/no-proto | singleExpression | `text=\.__proto__$` | pending #1032 conversion |
| ward:javascript/no-prototype-builtins | singleExpression | `text=^[\w$.]+\.(hasOwnProperty\|isPrototypeOf\|propertyIsEnumerable)\(` | pending #1032 conversion |
| ward:javascript/no-re-export-all | exportStatement | `text=^export\*from` | pending #1032 conversion |
| ward:javascript/no-regex-spaces | RegularExpressionLiteral | `text=(?<!\\) {2,}` | pending #1032 conversion |
| ward:javascript/no-render-return-value | variableDeclaration | `text=^[\w$]+=ReactDOM\.render\(` | pending #1032 conversion |
| ward:javascript/no-script-url | StringLiteral | `text=(?i)^["\x27\x60]javascript:` | pending #1032 conversion |
| ward:javascript/no-self-assign | singleExpression | `text=^([\w$.]+)=\1$` | pending #1032 conversion |
| ward:javascript/no-self-compare | singleExpression | `text=^([\w$.]+)(===\|!==\|==\|!=\|<=\|>=\|<\|>)\1$` | pending #1032 conversion |
| ward:javascript/no-shadow-restricted-names | assignable,identifierOrKeyWord | `text=^(NaN\|Infinity\|undefined\|eval\|arguments)$` | pending #1032 conversion |
| ward:javascript/no-skipped-tests | singleExpression | `text=^((describe\|it\|test)\.skip\|x(describe\|it\|test))\(` | pending #1032 conversion |
| ward:javascript/no-sparse-arrays | elementList | `text=^(,\|[^\x22\x27\x60\[\]]*?,,)` | pending #1032 conversion |
| ward:javascript/no-static-only-class | classDeclaration | `text=^class[\w$]+(extends[\w.$]+)?\{(static[^{};]*(\{[^{}]*\}\|;))+\}$` | pending #1032 conversion |
| ward:javascript/no-string-case-mismatch | singleExpression | `text=^[\w$.]+\.toLowerCase\(\)(===?\|!==?)[\"\x27][^\"\x27]*[A-Z]\|^[\w$.]+\.toUpperCase\(\)(===?\|!==?)[\"...` | pending #1032 conversion |
| ward:javascript/no-substr | singleExpression | `text=\.substr\(` | pending #1032 conversion |
| ward:javascript/no-template-curly-in-string | StringLiteral | `text=\$\{[^}]+\}` | pending #1032 conversion |
| ward:javascript/no-then-property | propertyAssignment | `text=^then\s*:` | pending #1032 conversion |
| ward:javascript/no-this-in-static | classElement | `text=^static(async)?[\w$]+\(.*this[.\[]` | pending #1032 conversion |
| ward:javascript/no-throw-literal | throwStatement | `text=^throw(["\x27\x60\d]\|null\|undefined\|true\|false)` | pending #1032 conversion |
| ward:javascript/no-undef-init | variableDeclaration | `text=(?<![=!<>])=undefined$` | pending #1032 conversion |
| ward:javascript/no-unneeded-ternary | singleExpression | `text=^.+\?(true:false\|false:true)$` | pending #1032 conversion |
| ward:javascript/no-unused-instantiation | expressionStatement | `text=^new[\w$.]+\([^)]*\);?$` | pending #1032 conversion |
| ward:javascript/no-unused-labels | labelledStatement | `text=^(\w+):(?![\s\S]*(?:break\|continue)\1(?![\w$]))` | pending #1032 conversion |
| ward:javascript/no-unused-template-literal | singleExpression | `text=^[^$\\\r\n"\x27]*$` | pending #1032 conversion |
| ward:javascript/no-useless-call | singleExpression | `text=^([\w$]+)(?:\.[\w$]+)*\.(call\|apply)\(\1[,)]` | pending #1032 conversion |
| ward:javascript/no-useless-catch | tryStatement | `text=^(?!.*finally)[\s\S]*catch\(([\w$]+)\)\{throw\1;?\}$` | pending #1032 conversion |
| ward:javascript/no-useless-catch-binding | catchProduction | `text=(?s)^catch\(([\w$]+)\)\{(throw\1;?\|(?!.*(?:(?<![\w$.])\|(?<=throw\|return\|typeof\|await\|void\|delet...` | pending #1032 conversion |
| ward:javascript/no-useless-continue | iterationStatement | `text=^(for\|while)\(.*continue;?\}$` | pending #1032 conversion |
| ward:javascript/no-useless-lone-block-statements | statement | `text=^\{(?![\s\S]*(?<![\w$])(let\|const\|class\|function)[\w$])[\s\S]*\}$` | pending #1032 conversion |
| ward:javascript/no-useless-rename | importAliasName,exportAliasName | `text=^([\w$]+)as\1$` | pending #1032 conversion |
| ward:javascript/no-useless-string-raw | singleExpression | `text=^String\.raw[^\\$]*$` | pending #1032 conversion |
| ward:javascript/no-useless-switch-case | switchStatement | `text=case[^:;{}]+:default:` | pending #1032 conversion |
| ward:javascript/no-xor-as-exponentiation | singleExpression | `text=^\d+\^\d+$` | pending #1032 conversion |
| ward:javascript/permissive-cors | singleExpression | `text=^cors\(\)$\|^cors\(\{[^{}]*\borigin:(?:[\"\x27]\*[\"\x27]\|true)(?:,\|\})\|^(?:\w+\.)+(?:setHeader\|he...` | pending #1032 conversion |
| ward:javascript/prefer-exponentiation-operator | singleExpression | `text=^Math\.pow\(` | pending #1032 conversion |
| ward:javascript/prefer-numeric-literals | singleExpression | `text=^(Number\.)?parseInt\((?:[\"\x27][01]+[\"\x27],2\|[\"\x27][0-7]+[\"\x27],8\|[\"\x27][0-9a-fA-F]+[\"\x2...` | pending #1032 conversion |
| ward:javascript/prefer-object-has-own | singleExpression | `text=^Object\.prototype\.hasOwnProperty\.call\(` | pending #1032 conversion |
| ward:javascript/prefer-spread | singleExpression | `text=^[\w$.]+\.apply\((undefined\|null),` | pending #1032 conversion |
| ward:javascript/prototype-pollution | singleExpression | `text=^(?=\w)[\w.\[\]"\x27]*__proto__[\w.\[\]"\x27]*=(?!\{(?:[\w"\x27]+:(?:-?[\d.]+\|"[^"]*"\|\x27[^\x27]*\x...` | pending #1032 conversion |
| ward:javascript/radix | singleExpression | `text=^(Number\.)?parseInt\([^,]*\)$` | pending #1032 conversion |
| ward:javascript/static-iv | singleExpression | `text=^(?:\w+\.)?create(?:Cipheriv\|Decipheriv)\(.*,(?:"[^"]*"\|\x27[^\x27]*\x27\|Buffer\.alloc\(\d+\)\|Buff...` | pending #1032 conversion |
| ward:javascript/symbol-description | singleExpression | `text=^Symbol\(\)$` | pending #1032 conversion |
| ward:javascript/tls-verification-disabled | propertyAssignment,singleExpression | `text=^(?:rejectUnauthorized\|strictSSL):false$\|^process\.env\.NODE_TLS_REJECT_UNAUTHORIZED=[\"\x27]?0[\"\x...` | pending #1032 conversion |
| ward:javascript/unfinished-aead | functionBody | `text=^(?!.*\.final\()(?!.*return(?:\w+\.)?create)(?=.*\.update\().*\bcreate(?:Cipheriv\|Decipheriv)\([\"\x2...` | pending #1032 conversion |
| ward:javascript/use-array-find | singleExpression | `text=\.filter\(.*\)\[0\]$` | pending #1032 conversion |
| ward:javascript/use-date-now | singleExpression | `text=^newDate\(\)\.getTime\(\)$` | pending #1032 conversion |
| ward:javascript/use-flat-map | singleExpression | `text=\.map\(.*\)\.flat\(\)$` | pending #1032 conversion |
| ward:javascript/use-flat-math-min-max | singleExpression | `text=^Math\.(min\|max)\(\s*Math\.\1\(\|^Math\.(min\|max)\([^()]*,\s*Math\.\2\(` | pending #1032 conversion |
| ward:javascript/use-index-of | singleExpression | `text=\.findIndex\(\(?([\w$]+)\)?=>\1===[\w$.]+\)$` | pending #1032 conversion |
| ward:javascript/use-is-array | singleExpression | `text=^[\w$.]+instanceofArray$` | pending #1032 conversion |
| ward:javascript/use-isnan | singleExpression | `text=^(Number\.)?NaN(===\|!==\|==\|!=\|<=\|>=\|<\|>)\|(===\|!==\|==\|!=\|<=\|>=\|<\|>)(Number\.)?NaN$` | pending #1032 conversion |
| ward:javascript/use-json-import-attributes | importStatement | `text=from[\"\x27][^\"\x27]+\.json[\"\x27];?$` | pending #1032 conversion |
| ward:javascript/use-math-min-max | singleExpression | `text=^([\w.]+) *[<>]=? *([\w.]+) *\? *\1 *: *\2$\|^([\w.]+) *[<>]=? *([\w.]+) *\? *\4 *: *\3$` | pending #1032 conversion |
| ward:javascript/use-modern-math-apis | singleExpression | `text=^Math\.log\([^()]*\) *(\* *Math\.LOG10E\|/ *Math\.LN10)\b\|^Math\.log\([^()]*\) */ *Math\.LN2\b\|^Math...` | pending #1032 conversion |
| ward:javascript/use-nodejs-import-protocol | importStatement | `text=from[\"\x27](assert\|buffer\|child_process\|cluster\|crypto\|dns\|events\|fs\|http\|https\|net\|os\|pa...` | pending #1032 conversion |
| ward:javascript/use-number-to-fixed-digits-argument | singleExpression | `text=\.toFixed\(\)$` | pending #1032 conversion |
| ward:javascript/use-simple-number-keys | propertyName | `text=^(0[xXoObB]\w*\|\d*_[\d_.]*\|\d+n)$` | pending #1032 conversion |
| ward:javascript/use-throw-new-error | throwStatement | `text=^throw(Error\|TypeError\|RangeError\|SyntaxError\|ReferenceError\|EvalError\|URIError)\(` | pending #1032 conversion |
| ward:javascript/use-trim-start-end | singleExpression | `text=^[\w$.]+\.trim(Left\|Right)\(\)$` | pending #1032 conversion |
| ward:javascript/use-valid-for-direction | iterationStatement | `text=^for\([^;]*;[\w$]+<=?[^;]*;[\w$]+--\)\|^for\([^;]*;[\w$]+>=?[^;]*;[\w$]+\+\+\)` | pending #1032 conversion |
| ward:javascript/use-while | iterationStatement | `text=^for\(;[^;]+;\)` | pending #1032 conversion |
| ward:javascript/valid-typeof | singleExpression | `text=^(typeof[\w$.]+(===\|!==\|==\|!=)(?<q>["\x27])(?!(undefined\|object\|boolean\|number\|string\|function...` | pending #1032 conversion |
| ward:javascript/weak-argon2-parameters | singleExpression | `text=^(?:\w+\.)?argon2\.hash\(.*,\{[^{}]*(?:\bmemoryCost:(?:\d{1,4}\|1[0-8]\d{3}\|19[0-3]\d{2}\|194[0-4]\d\...` | pending #1032 conversion |
| ward:javascript/weak-cipher | singleExpression | `text=^(?:\w+\.)?create(?:Cipher\|Cipheriv\|Decipher\|Decipheriv)\([\"\x27](?i:des\|des-[\w-]+\|des3\|rc2\|r...` | pending #1032 conversion |
| ward:javascript/weak-gcm-tag-length | singleExpression | `text=^(?:\w+\.)?create(?:Cipheriv\|Decipheriv)\([\"\x27][\w-]*-gcm[\"\x27],.*\bauthTagLength:(?:[0-9]\|1[01...` | pending #1032 conversion |
| ward:javascript/weak-hash | singleExpression | `text=^(?:\w+\.)?createHash\([\"\x27](?i:md2\|md4\|md5\|sha-?1)[\"\x27]\)$\|^(?:\w+\.)*subtle\.digest\([\"\x...` | pending #1032 conversion |
| ward:javascript/weak-key-size | singleExpression | `text=^(?:\w+\.)?generateKeyPair(?:Sync)?\([\"\x27]rsa[\"\x27],\{[^{}]*modulusLength:(?:512\|768\|1024\|1536...` | pending #1032 conversion |
| ward:javascript/wildcard-post-message | singleExpression | `text=^(?:\w+\.)*postMessage\(.+,[\"\x27]\*[\"\x27](?:,\[[^\]]*\])?\)$` | pending #1032 conversion |
| ward:javascript/xml-external-entities | propertyAssignment | `text=^(?:noent\|dtdload):true$` | pending #1032 conversion |

### TYPESCRIPT

| rule | node kinds | text regexes | plan |
|---|---|---|---|
| ward:typescript/cdk-open-security-group | singleExpression | `text=^[\w.!?]+\.addIngressRule\((?:\w+\.)*Peer\.(?:anyIpv4\(\)\|anyIpv6\(\)\|ipv4\([\"\x27]0\.0\.0\.0/0[\"\...` | pending #1032 conversion |
| ward:typescript/cdk-public-bucket | singleExpression | `text=^new(?:\w+\.)*Bucket\(.*(?:\bpublicReadAccess:true\b\|\baccessControl:(?:\w+\.)*BucketAccessControl\.P...` | pending #1032 conversion |
| ward:typescript/cdk-unencrypted-storage | singleExpression | `text=^new(?:\w+\.)*(?:Bucket\|Queue)\(.*\bencryption:(?:\w+\.)*(?:BucketEncryption\|QueueEncryption)\.UNENC...` | pending #1032 conversion |
| ward:typescript/cdk-wildcard-iam-policy | singleExpression | `text=^new(?:\w+\.)*PolicyStatement\((?!.*\beffect:(?:\w+\.)*Effect\.DENY\b)(?=.*\bactions:\[(?:[^\]]*,)?[\"...` | pending #1032 conversion |
| ward:typescript/cookie-broad-scope | singleExpression | `text=^(?:(?:res\|response)\.cookie\|session\|cookieSession)\(.*\b(?:domain:[\"\x27]\.\|path:[\"\x27]/[\"\x2...` | pending #1032 conversion |
| ward:typescript/cookie-missing-http-only | singleExpression | `text=^(?!.*\bhttpOnly:)(?:res\|response)\.cookie\((?:[^,(){}]\|\([^()]*\))+,(?:[^,(){}]\|\([^()]*\))+(?:,\{...` | pending #1032 conversion |
| ward:typescript/cookie-missing-same-site | singleExpression | `text=^(?!.*\bsameSite:)(?:(?:res\|response)\.cookie\((?:[^,(){}]\|\([^()]*\))+,(?:[^,(){}]\|\([^()]*\))+(?:...` | pending #1032 conversion |
| ward:typescript/cookie-missing-secure | singleExpression | `text=^(?!.*\bsecure:)(?:(?:res\|response)\.cookie\((?:[^,(){}]\|\([^()]*\))+,(?:[^,(){}]\|\([^()]*\))+(?:,\...` | pending #1032 conversion |
| ward:typescript/dot-notation | StringLiteral | `text=^(.)[A-Za-z_$][A-Za-z0-9_$]*\1$` | pending #1032 conversion |
| ward:typescript/ecb-mode | singleExpression | `text=^(?:\w+\.)?create(?:Cipher\|Cipheriv\|Decipher\|Decipheriv)\([\"\x27][\w-]*-(?i:ecb)[\"\x27],(?:[^()]\...` | pending #1032 conversion |
| ward:typescript/empty-catch-block | block | `text=^\{\}$` | pending #1032 conversion |
| ward:typescript/for-direction | iterationStatement | `text=^for\((?:var\|let\|const)?(?<v>\w+)(?:=[^;]*)?;\k<v>(?:<\|<=)[^;]*;(?:\k<v>--\|--\k<v>\|\k<v>-=\d+)\)\...` | pending #1032 conversion |
| ward:typescript/hard-coded-secret | propertyAssignment,singleExpression | `text=^secret:[\"\x27][^"\x27$]+[\"\x27]$\|^jwt\.(?:sign\|verify)\(.*,[\"\x27][^"\x27]+[\"\x27](?:,\{[^{}]*\...` | pending #1032 conversion |
| ward:typescript/insecure-cookie | singleExpression | `text=^(?:res\|response)\.cookie\(.*\b(?:secure\|httpOnly):false\b.*\)$\|^(?:session\|cookieSession)\(\{.*\b...` | pending #1032 conversion |
| ward:typescript/insecure-random | variableDeclaration,propertyAssignment,functionDeclaration,propertyMemberDeclaration,singleExpression | `text=(?s)^(?:\w+\s+\|\*\s*)*[\w$.]*(?:(?i:token\|secret\|passw(?:or)?d\|salt\|nonce\|session\|csrf\|uuid)\|...` | pending #1032 conversion |
| ward:typescript/jwt-without-verification | propertyAssignment | `text=^algorithms?:\[?[\"\x27](?i:none)[\"\x27]\]?$` | pending #1032 conversion |
| ward:typescript/missing-frame-protection | program | `text=^(?!.*(?i:x-frame-options\|frame-ancestors\|frameguard\|helmet\())(?=.*\bexpress\(\))` | pending #1032 conversion |
| ward:typescript/need-braces | statement | `text=^(?!\{\|if\()` | pending #1032 conversion |
| ward:typescript/no-access-key | jsxAttribute | `text=^accessKey(?:=\|$)` | pending #1032 conversion |
| ward:typescript/no-accumulating-spread | singleExpression | `text=\.reduce\(\(?([\w$]+),[\w$]+\)?=>[\w$]*\(?\{\.\.\.\1` | pending #1032 conversion |
| ward:typescript/no-adjacent-spaces-in-regex | RegularExpressionLiteral | `text=^/[^/]*  ` | pending #1032 conversion |
| ward:typescript/no-alert | singleExpression | `text=^(window\.)?(alert\|confirm\|prompt)\(` | pending #1032 conversion |
| ward:typescript/no-approximative-numeric-constant | numericLiteral | `text=^(?:2\.(?:718(?:2(?:8(?:1(?:8(?:2(?:8(?:4(?:5(?:9(?:0(?:4(?:5)?)?)?)?)?)?)?)?)?)?)?)?\|7183\|718282\|7...` | pending #1032 conversion |
| ward:typescript/no-array-constructor | singleExpression | `text=^(new)?Array\(\)$\|^(new)?Array\([^,()]*,` | pending #1032 conversion |
| ward:typescript/no-assign-in-expressions | ifStatement,iterationStatement | `text=^(if\|while)\([\w$.]+=[^=>]` | pending #1032 conversion |
| ward:typescript/no-async-promise-executor | singleExpression | `text=^newPromise\(async(\(\|function)` | pending #1032 conversion |
| ward:typescript/no-banned-types | typeReference | `text=^(String\|Boolean\|Number\|Symbol\|BigInt\|Object\|Function)$` | pending #1032 conversion |
| ward:typescript/no-caller | singleExpression | `text=\.(caller\|callee)$` | pending #1032 conversion |
| ward:typescript/no-case-declarations | variableStatement,classDeclaration,functionDeclaration | `text=^(let\|const\|class\|function\|async)` | pending #1032 conversion |
| ward:typescript/no-compare-neg-zero | singleExpression | `text=-0$` | pending #1032 conversion |
| ward:typescript/no-const-enum | enumDeclaration | `text=^(declare)?constenum` | pending #1032 conversion |
| ward:typescript/no-constant-condition | ifStatement,iterationStatement,singleExpression | `text=^(if\((true\|false\|null\|\d+\|"[^"]*"\|\x27[^\x27]*\x27)\)\|while\((false\|null\|\d+\|"[^"]*"\|\x27[^...` | pending #1032 conversion |
| ward:typescript/no-control-regex | RegularExpressionLiteral | `text=\\x[01][0-9a-fA-F]\|\\u00[01][0-9a-fA-F]` | pending #1032 conversion |
| ward:typescript/no-dangerously-set-inner-html | jsxAttribute | `text=^dangerouslySetInnerHTML(?:=\|$)` | pending #1032 conversion |
| ward:typescript/no-default-export | sourceElement | `text=^exportdefault` | pending #1032 conversion |
| ward:typescript/no-delete | singleExpression | `text=^delete` | pending #1032 conversion |
| ward:typescript/no-delete-var | singleExpression | `text=^delete[\w$]+$` | pending #1032 conversion |
| ward:typescript/no-distracting-elements | jsxOpeningElement,jsxSelfClosingElement | `text=^<(?:blink\|marquee)(?:[>/]\|[\w-]+=)` | pending #1032 conversion |
| ward:typescript/no-div-regex | RegularExpressionLiteral | `text=^/=` | pending #1032 conversion |
| ward:typescript/no-document-cookie | singleExpression | `text=^(window\.)?document\.cookie$` | pending #1032 conversion |
| ward:typescript/no-empty-character-class | RegularExpressionLiteral | `text=(?<!\\)\[\]` | pending #1032 conversion |
| ward:typescript/no-empty-interface | interfaceDeclaration | `text=^(export)?(declare)?interface[\w$]+(<[^{]*>)?(extends[\w$.,<>]+)?\{\};?$` | pending #1032 conversion |
| ward:typescript/no-empty-object-type | objectType | `text=^\{\}$` | pending #1032 conversion |
| ward:typescript/no-empty-pattern | objectLiteral,arrayLiteral | `text=^(\{\}\|\[\])$` | pending #1032 conversion |
| ward:typescript/no-empty-static-block | classElement | `text=^static\{\}$` | pending #1032 conversion |
| ward:typescript/no-empty-type-parameters | typeParameters | `text=^<\s*>$` | pending #1032 conversion |
| ward:typescript/no-eval | singleExpression | `text=^(window\.)?eval\(` | pending #1032 conversion |
| ward:typescript/no-extend-native | singleExpression | `text=^(Object\|Array\|String\|Number\|Boolean\|Function\|Date\|RegExp\|Symbol\|Map\|Set\|Promise)\.prototype\.` | pending #1032 conversion |
| ward:typescript/no-extra-boolean-cast | singleExpression | `text=^!!` | pending #1032 conversion |
| ward:typescript/no-flat-map-identity | singleExpression | `text=\.flatMap\(\s*(\w+)\s*=>\s*\1\s*\)` | pending #1032 conversion |
| ward:typescript/no-focused-tests | singleExpression | `text=^((describe\|it\|test)\.only\|f(describe\|it\|test))\(` | pending #1032 conversion |
| ward:typescript/no-for-each | singleExpression | `text=^[\w$.]+\.forEach\(` | pending #1032 conversion |
| ward:typescript/no-for-in | iterationStatement | `text=^for` | pending #1032 conversion |
| ward:typescript/no-global-assign | singleExpression | `text=^(undefined\|NaN\|Infinity\|Object\|Array\|String\|Number\|Boolean\|Math\|JSON\|Date\|Symbol\|Promise\...` | pending #1032 conversion |
| ward:typescript/no-global-eval | singleExpression | `text=^eval\(` | pending #1032 conversion |
| ward:typescript/no-global-is-finite | singleExpression | `text=^(window\.)?isFinite\(` | pending #1032 conversion |
| ward:typescript/no-global-is-nan | singleExpression | `text=^(window\.)?isNaN\(` | pending #1032 conversion |
| ward:typescript/no-implied-eval | singleExpression,variableDeclaration | `text=^(window\.\|globalThis\.)?(setTimeout\|setInterval\|setImmediate)\(("\|\x27\|\x60)` | pending #1032 conversion |
| ward:typescript/no-invalid-builtin-instantiation | singleExpression | `text=^new(Symbol\|BigInt)\([^)]*\)$` | pending #1032 conversion |
| ward:typescript/no-iterator | singleExpression | `text=\.__iterator__$` | pending #1032 conversion |
| ward:typescript/no-jsx-namespace | jsxElementName | `text=:` | pending #1032 conversion |
| ward:typescript/no-misrefactored-shorthand-assign | singleExpression | `text=^([\w$.]+)(\+\|-\|\*\|/\|%\|&\|\\|\|\^\|<<\|>>)=\1\2` | pending #1032 conversion |
| ward:typescript/no-namespace-import | importStatement | `text=^import\*as` | pending #1032 conversion |
| ward:typescript/no-new-func | singleExpression | `text=^(new)?Function\(` | pending #1032 conversion |
| ward:typescript/no-new-native-nonconstructor | singleExpression | `text=^new(Symbol\|BigInt)\(` | pending #1032 conversion |
| ward:typescript/no-new-wrappers | singleExpression | `text=^new(String\|Number\|Boolean)\(` | pending #1032 conversion |
| ward:typescript/no-non-null-assertion | singleExpression | `text=^[\w$.()\[\]]+!$` | pending #1032 conversion |
| ward:typescript/no-obj-calls | singleExpression | `text=^(Math\|JSON\|Reflect\|Atomics)\(` | pending #1032 conversion |
| ward:typescript/no-obsolete-tags | jsxElementName | `text=^(?:acronym\|applet\|basefont\|bgsound\|big\|blink\|center\|dir\|font\|frame\|frameset\|isindex\|keyge...` | pending #1032 conversion |
| ward:typescript/no-process-env | singleExpression | `text=^process\.env(\.\|\[)` | pending #1032 conversion |
| ward:typescript/no-proto | singleExpression | `text=\.__proto__$` | pending #1032 conversion |
| ward:typescript/no-prototype-builtins | singleExpression | `text=^[\w$.]+\.(hasOwnProperty\|isPrototypeOf\|propertyIsEnumerable)\(` | pending #1032 conversion |
| ward:typescript/no-re-export-all | exportStatement | `text=^export\*from` | pending #1032 conversion |
| ward:typescript/no-regex-spaces | RegularExpressionLiteral | `text=(?<!\\) {2,}` | pending #1032 conversion |
| ward:typescript/no-render-return-value | variableDeclaration | `text=^[\w$]+=ReactDOM\.render\(` | pending #1032 conversion |
| ward:typescript/no-require-imports | singleExpression,importEqualsDeclaration | `text=^(require\(\|import[\w$]+=require\()` | pending #1032 conversion |
| ward:typescript/no-script-url | StringLiteral | `text=(?i)^["\x27\x60]javascript:` | pending #1032 conversion |
| ward:typescript/no-self-assign | singleExpression | `text=^([\w$.]+)=\1$` | pending #1032 conversion |
| ward:typescript/no-self-compare | singleExpression | `text=^([\w$.]+)(===\|!==\|==\|!=\|<=\|>=\|<\|>)\1$` | pending #1032 conversion |
| ward:typescript/no-shadow-restricted-names | assignable,identifierOrKeyWord | `text=^(NaN\|Infinity\|undefined\|eval\|arguments)$` | pending #1032 conversion |
| ward:typescript/no-skipped-tests | singleExpression | `text=^((describe\|it\|test)\.skip\|x(describe\|it\|test))\(` | pending #1032 conversion |
| ward:typescript/no-sparse-arrays | elementList | `text=^(,\|[^\x22\x27\x60\[\]]*?,,)` | pending #1032 conversion |
| ward:typescript/no-static-only-class | classDeclaration | `text=^class[\w$]+(extends[\w.$]+)?\{(static[^{};]*(\{[^{}]*\}\|;))+\}$` | pending #1032 conversion |
| ward:typescript/no-string-case-mismatch | singleExpression | `text=^[\w$.]+\.toLowerCase\(\)(===?\|!==?)[\"\x27][^\"\x27]*[A-Z]\|^[\w$.]+\.toUpperCase\(\)(===?\|!==?)[\"...` | pending #1032 conversion |
| ward:typescript/no-substr | singleExpression | `text=\.substr\(` | pending #1032 conversion |
| ward:typescript/no-template-curly-in-string | StringLiteral | `text=\$\{[^}]+\}` | pending #1032 conversion |
| ward:typescript/no-then-property | propertyAssignment | `text=^then\s*:` | pending #1032 conversion |
| ward:typescript/no-this-in-static | classElement | `text=^static(async)?[\w$]+\(.*this[.\[]` | pending #1032 conversion |
| ward:typescript/no-throw-literal | throwStatement | `text=^throw(["\x27\x60\d]\|null\|undefined\|true\|false)` | pending #1032 conversion |
| ward:typescript/no-undef-init | variableDeclaration | `text=(?<![=!<>])=undefined$` | pending #1032 conversion |
| ward:typescript/no-unnecessary-type-constraint | typeParameter | `text=^[A-Za-z_$][A-Za-z0-9_$]*extends(any\|unknown)$` | pending #1032 conversion |
| ward:typescript/no-unneeded-ternary | singleExpression | `text=^.+\?(true:false\|false:true)$` | pending #1032 conversion |
| ward:typescript/no-unsafe-function-type | typeReference | `text=^Function(<.*)?$` | pending #1032 conversion |
| ward:typescript/no-unused-instantiation | expressionStatement | `text=^new[\w$.]+\([^)]*\);?$` | pending #1032 conversion |
| ward:typescript/no-unused-labels | labelledStatement | `text=^(\w+):(?![\s\S]*(?:break\|continue)\1(?![\w$]))` | pending #1032 conversion |
| ward:typescript/no-unused-template-literal | singleExpression | `text=^[^$\\\r\n"\x27]*$` | pending #1032 conversion |
| ward:typescript/no-useless-call | singleExpression | `text=^([\w$]+)(?:\.[\w$]+)*\.(call\|apply)\(\1[,)]` | pending #1032 conversion |
| ward:typescript/no-useless-catch | tryStatement | `text=^(?!.*finally)[\s\S]*catch\(([\w$]+)\)\{throw\1;?\}$` | pending #1032 conversion |
| ward:typescript/no-useless-catch-binding | catchProduction | `text=(?s)^catch\(([\w$]+)\)\{(throw\1;?\|(?!.*(?:(?<![\w$.])\|(?<=throw\|return\|typeof\|await\|void\|delet...` | pending #1032 conversion |
| ward:typescript/no-useless-continue | iterationStatement | `text=^(for\|while)\(.*continue;?\}$` | pending #1032 conversion |
| ward:typescript/no-useless-lone-block-statements | statement | `text=^\{(?![\s\S]*(?<![\w$])(let\|const\|class\|function)[\w$])[\s\S]*\}$` | pending #1032 conversion |
| ward:typescript/no-useless-rename | importAliasName,exportAliasName | `text=^([\w$]+)as\1$` | pending #1032 conversion |
| ward:typescript/no-useless-string-raw | singleExpression | `text=^String\.raw[^\\$]*$` | pending #1032 conversion |
| ward:typescript/no-useless-switch-case | switchStatement | `text=case[^:;{}]+:default:` | pending #1032 conversion |
| ward:typescript/no-wrapper-object-types | typeReference | `text=^(Boolean\|Number\|String\|Symbol\|BigInt\|Object)(<.*)?$` | pending #1032 conversion |
| ward:typescript/no-xor-as-exponentiation | singleExpression | `text=^\d+\^\d+$` | pending #1032 conversion |
| ward:typescript/permissive-cors | singleExpression | `text=^cors\(\)$\|^cors\(\{[^{}]*\borigin:(?:[\"\x27]\*[\"\x27]\|true)(?:,\|\})\|^(?:\w+\.)+(?:setHeader\|he...` | pending #1032 conversion |
| ward:typescript/prefer-exponentiation-operator | singleExpression | `text=^Math\.pow\(` | pending #1032 conversion |
| ward:typescript/prefer-literal-enum-member | enumMember | `text==(?!-?[0-9]+(?:\.[0-9]+)?$)(?![\x27"].*[\x27"]$)` | pending #1032 conversion |
| ward:typescript/prefer-namespace-keyword | namespaceDeclaration | `text=^module[A-Za-z_$]` | pending #1032 conversion |
| ward:typescript/prefer-numeric-literals | singleExpression | `text=^(Number\.)?parseInt\((?:[\"\x27][01]+[\"\x27],2\|[\"\x27][0-7]+[\"\x27],8\|[\"\x27][0-9a-fA-F]+[\"\x2...` | pending #1032 conversion |
| ward:typescript/prefer-object-has-own | singleExpression | `text=^Object\.prototype\.hasOwnProperty\.call\(` | pending #1032 conversion |
| ward:typescript/prefer-optional-chain | singleExpression | `text=^([\w$]+)&&\1\.[\w$.()]+$` | pending #1032 conversion |
| ward:typescript/prefer-spread | singleExpression | `text=^[\w$.]+\.apply\((undefined\|null),` | pending #1032 conversion |
| ward:typescript/prototype-pollution | singleExpression | `text=^(?=\w)[\w.\[\]"\x27]*__proto__[\w.\[\]"\x27]*=(?!\{(?:[\w"\x27]+:(?:-?[\d.]+\|"[^"]*"\|\x27[^\x27]*\x...` | pending #1032 conversion |
| ward:typescript/radix | singleExpression,variableDeclaration | `text=^(Number\.)?parseInt\([^,]*\)$` | pending #1032 conversion |
| ward:typescript/static-iv | singleExpression | `text=^(?:\w+\.)?create(?:Cipheriv\|Decipheriv)\(.*,(?:"[^"]*"\|\x27[^\x27]*\x27\|Buffer\.alloc\(\d+\)\|Buff...` | pending #1032 conversion |
| ward:typescript/symbol-description | singleExpression | `text=^Symbol\(\)$` | pending #1032 conversion |
| ward:typescript/tls-verification-disabled | propertyAssignment,singleExpression | `text=^(?:rejectUnauthorized\|strictSSL):false$\|^process\.env\.NODE_TLS_REJECT_UNAUTHORIZED=[\"\x27]?0[\"\x...` | pending #1032 conversion |
| ward:typescript/unfinished-aead | functionBody | `text=^(?!.*\.final\()(?!.*return(?:\w+\.)?create)(?=.*\.update\().*\bcreate(?:Cipheriv\|Decipheriv)\([\"\x2...` | pending #1032 conversion |
| ward:typescript/use-array-find | singleExpression | `text=\.filter\(.*\)\[0\]$` | pending #1032 conversion |
| ward:typescript/use-date-now | singleExpression | `text=^newDate\(\)\.getTime\(\)$` | pending #1032 conversion |
| ward:typescript/use-flat-map | singleExpression | `text=\.map\(.*\)\.flat\(\)$` | pending #1032 conversion |
| ward:typescript/use-flat-math-min-max | singleExpression | `text=^Math\.(min\|max)\(\s*Math\.\1\(\|^Math\.(min\|max)\([^()]*,\s*Math\.\2\(` | pending #1032 conversion |
| ward:typescript/use-index-of | singleExpression | `text=\.findIndex\(\(?([\w$]+)\)?=>\1===[\w$.]+\)$` | pending #1032 conversion |
| ward:typescript/use-is-array | singleExpression | `text=^[\w$.]+instanceofArray$` | pending #1032 conversion |
| ward:typescript/use-isnan | singleExpression | `text=^(Number\.)?NaN(===\|!==\|==\|!=\|<=\|>=\|<\|>)\|(===\|!==\|==\|!=\|<=\|>=\|<\|>)(Number\.)?NaN$` | pending #1032 conversion |
| ward:typescript/use-json-import-attributes | importStatement | `text=from[\"\x27][^\"\x27]+\.json[\"\x27];?$` | pending #1032 conversion |
| ward:typescript/use-math-min-max | singleExpression | `text=^([\w.]+) *[<>]=? *([\w.]+) *\? *\1 *: *\2$\|^([\w.]+) *[<>]=? *([\w.]+) *\? *\4 *: *\3$` | pending #1032 conversion |
| ward:typescript/use-modern-math-apis | singleExpression | `text=^Math\.log\([^()]*\) *(\* *Math\.LOG10E\|/ *Math\.LN10)\b\|^Math\.log\([^()]*\) */ *Math\.LN2\b\|^Math...` | pending #1032 conversion |
| ward:typescript/use-nodejs-import-protocol | importStatement | `text=from[\"\x27](assert\|buffer\|child_process\|cluster\|crypto\|dns\|events\|fs\|http\|https\|net\|os\|pa...` | pending #1032 conversion |
| ward:typescript/use-number-to-fixed-digits-argument | singleExpression | `text=\.toFixed\(\)$` | pending #1032 conversion |
| ward:typescript/use-shorthand-function-type | interfaceDeclaration | `text=^(export)?interface[\w$]+(<[^{]*>)?\{\([^)]*\):[^;,}]+;?\}$` | pending #1032 conversion |
| ward:typescript/use-simple-number-keys | propertyName | `text=^(0[xXoObB]\w*\|\d*_[\d_.]*\|\d+n)$` | pending #1032 conversion |
| ward:typescript/use-throw-new-error | throwStatement | `text=^throw(Error\|TypeError\|RangeError\|SyntaxError\|ReferenceError\|EvalError\|URIError)\(` | pending #1032 conversion |
| ward:typescript/use-trim-start-end | singleExpression | `text=^[\w$.]+\.trim(Left\|Right)\(\)$` | pending #1032 conversion |
| ward:typescript/use-valid-for-direction | iterationStatement | `text=^for\([^;]*;[\w$]+<=?[^;]*;[\w$]+--\)\|^for\([^;]*;[\w$]+>=?[^;]*;[\w$]+\+\+\)` | pending #1032 conversion |
| ward:typescript/use-while | iterationStatement | `text=^for\(;[^;]+;\)` | pending #1032 conversion |
| ward:typescript/valid-typeof | singleExpression | `text=^(typeof[\w$.]+(===\|!==\|==\|!=)(?<q>["\x27])(?!(undefined\|object\|boolean\|number\|string\|function...` | pending #1032 conversion |
| ward:typescript/weak-argon2-parameters | singleExpression | `text=^(?:\w+\.)?argon2\.hash\(.*,\{[^{}]*(?:\bmemoryCost:(?:\d{1,4}\|1[0-8]\d{3}\|19[0-3]\d{2}\|194[0-4]\d\...` | pending #1032 conversion |
| ward:typescript/weak-cipher | singleExpression | `text=^(?:\w+\.)?create(?:Cipher\|Cipheriv\|Decipher\|Decipheriv)\([\"\x27](?i:des\|des-[\w-]+\|des3\|rc2\|r...` | pending #1032 conversion |
| ward:typescript/weak-gcm-tag-length | singleExpression | `text=^(?:\w+\.)?create(?:Cipheriv\|Decipheriv)\([\"\x27][\w-]*-gcm[\"\x27],.*\bauthTagLength:(?:[0-9]\|1[01...` | pending #1032 conversion |
| ward:typescript/weak-hash | singleExpression | `text=^(?:\w+\.)?createHash\([\"\x27](?i:md2\|md4\|md5\|sha-?1)[\"\x27]\)$\|^(?:\w+\.)*subtle\.digest\([\"\x...` | pending #1032 conversion |
| ward:typescript/weak-key-size | singleExpression | `text=^(?:\w+\.)?generateKeyPair(?:Sync)?\([\"\x27]rsa[\"\x27],\{[^{}]*modulusLength:(?:512\|768\|1024\|1536...` | pending #1032 conversion |
| ward:typescript/wildcard-post-message | singleExpression | `text=^(?:\w+\.)*postMessage\(.+,[\"\x27]\*[\"\x27](?:,\[[^\]]*\])?\)$` | pending #1032 conversion |
| ward:typescript/xml-external-entities | propertyAssignment | `text=^(?:noent\|dtdload):true$` | pending #1032 conversion |

### java

| rule | node kinds | text regexes | plan |
|---|---|---|---|
| ward:java/add-empty-string | expression | `text=^""\+[^+]+$\|^[^+]+\+""$` | pending #1032 conversion |
| ward:java/am-creates-empty-jar-file-entry | block | `text=^\{[^{}]*?(\w+)\.putNextEntry\(new(java\.util\.jar\.)?JarEntry\([^;]*\)\);\1\.closeEntry\(\)` | pending #1032 conversion |
| ward:java/am-creates-empty-zip-file-entry | block | `text=^\{[^{}]*?(\w+)\.putNextEntry\(new(java\.util\.zip\.)?ZipEntry\([^;]*\)\);\1\.closeEntry\(\)` | pending #1032 conversion |
| ward:java/android-injection-before-super | methodDeclaration | `text=^void(?<m>onCreate\|onAttach\|onReceive)\(.*\)\{.*super\.\k<m>\(.*(?:AndroidInjection\|AndroidSupportI...` | pending #1032 conversion |
| ward:java/append-character-with-char | methodCall | `text=^append\("(?:[^"\\]\|\\.)"\)$` | pending #1032 conversion |
| ward:java/array-record-component | typeType | `text=(\[\]\|\.\.\.)$` | pending #1032 conversion |
| ward:java/array-type-style | variableDeclaratorId | `text=\]$` | pending #1032 conversion |
| ward:java/ase-assertion-with-side-effect | statement | `text=^assert[^:;]*(?:\+\+\|--\|[^=!<>]=[^=])` | pending #1032 conversion |
| ward:java/ase-assertion-with-side-effect-method | statement | `text=^assert[^:;]*\.(?:add\|remove\|put\|set\|clear\|push\|pop\|poll\|offer\|delete\|write\|append\|insert\...` | pending #1032 conversion |
| ward:java/assert-equals-argument-order | methodCall | `text=^assertEquals\((?!"\|-?\d\|true\|false\|null)[^,]*,(?:"[^"]*"\|-?\d[\w.]*\|true\|false\|null)\)$` | pending #1032 conversion |
| ward:java/assignment-in-operand | statement | `text=^(?:if\|while)\((?:"(?:[^"\\]\|\\.)*+"\|\x27(?:[^\x27\\]\|\\.)*+\x27\|[^{};"\x27])*?(?:\w=[^=]\|\w(?:\...` | pending #1032 conversion |
| ward:java/avoid-accessibility-alteration | methodCall | `parent-text=^(?!this\.setAccessible\(\|setAccessible\(\|(?!(?:java\.lang\.reflect\.)?AccessibleObject\.)[A-...` | pending #1032 conversion |
| ward:java/avoid-array-loops | statement>'for' | `text=^for\(.*\)\{?\w+\[(\w+)\]=\w+\[\1\];\}?$` | pending #1032 conversion |
| ward:java/avoid-calendar-date-creation | expression | `text=^(?:java\.util\.)?(?:Gregorian)?Calendar\.getInstance\(\)\.(?:getTime\|getTimeInMillis)\(\)$\|^new(?:j...` | pending #1032 conversion |
| ward:java/avoid-calling-finalize | methodCall | `text=^finalize\(\)$` | pending #1032 conversion |
| ward:java/avoid-decimal-literals-in-big-decimal-constructor | expression | `text=^new(?:java\.math\.)?BigDecimal\((?:-?(?:\d*\.\d+\|\d+\.\d*)\|-?\d+[dDfF])(?:,[^()]*)?\)$` | pending #1032 conversion |
| ward:java/avoid-dollar-signs | identifier | `text=\$` | pending #1032 conversion |
| ward:java/avoid-escaped-unicode-characters | STRING_LITERAL,CHAR_LITERAL,TEXT_BLOCK | `text=(?<!\\)(\\\\)*\\u+[0-9a-fA-F]{4}` | pending #1032 conversion |
| ward:java/avoid-file-stream | expression | `text=^new(?:java\.io\.)?(?:File(?:Input\|Output)Stream\|File(?:Reader\|Writer))\([^()]*+(?:\([^()]*\)[^()]*...` | pending #1032 conversion |
| ward:java/avoid-instanceof-checks-in-catch-clause | expression | `text=^\w+instanceof\w+$` | pending #1032 conversion |
| ward:java/avoid-message-digest-field | typeType | `text=^(java\.security\.)?MessageDigest(<.*)?$` | pending #1032 conversion |
| ward:java/avoid-multiple-unary-operators | expression | `text=^(?!--\|\+\+)(?:[!~][!~+-]\|[+-][!~+-])` | pending #1032 conversion |
| ward:java/avoid-no-argument-super-constructor-call | methodCall | `text=^super\(\)$; parent-text=^super\(\)$` | pending #1032 conversion |
| ward:java/avoid-print-stack-trace | methodCall | `text=^printStackTrace\(\)$` | pending #1032 conversion |
| ward:java/avoid-rethrowing-exception | catchClause | `text=(?s)^catch\((?:final)?[\w.<>?,&\|]+?(\w+)\)\{throw\1;\}$` | pending #1032 conversion |
| ward:java/avoid-string-buffer-field | typeType | `text=^(java\.lang\.)?StringBuffer(<.*)?$` | pending #1032 conversion |
| ward:java/avoid-synchronized-statement | statement | `text=^synchronized\(` | pending #1032 conversion |
| ward:java/avoid-thread-group | expression | `text=^new(?:java\.lang\.)?ThreadGroup\([^()]*+(?:\([^()]*\)[^()]*+)*+\)$\|^[\w.()]*\.getThreadGroup\(\)$` | pending #1032 conversion |
| ward:java/avoid-throwing-new-instance-of-same-exception | catchClause | `text=(?s)^catch\((?:final)?([\w.]+?)(\w+)\)\{thrownew\1\(\2\);\}$` | pending #1032 conversion |
| ward:java/avoid-throwing-null-pointer-exception | statement | `text=^thrownew(java\.lang\.)?NullPointerException\(` | pending #1032 conversion |
| ward:java/avoid-unchecked-exceptions-in-signatures | qualifiedNameList | `text=(^\|,)\s*(java\.lang\.)?(RuntimeException\|IllegalArgumentException\|IllegalStateException\|NullPointe...` | pending #1032 conversion |
| ward:java/avoid-using-hard-coded-ip | literal | `text=^"(?:(?:(?:25[0-5]\|2[0-4]\d\|1\d\d\|[1-9]?\d)\.){3}(?:25[0-5]\|2[0-4]\d\|1\d\d\|[1-9]?\d)\|(?:[0-9a-f...` | pending #1032 conversion |
| ward:java/avoid-using-native-code | expression | `text=^(?:System\|Runtime\.getRuntime\(\))\.(?:loadLibrary\|load)\(` | pending #1032 conversion |
| ward:java/avoid-using-octal-values | literal | `text=^0[0-9_]+[lL]?$` | pending #1032 conversion |
| ward:java/ban-class-loader | expression | `text=^new(?:java\.net\.)?URLClassLoader\(` | pending #1032 conversion |
| ward:java/bc-vacuous-instanceof | expression | `text=^\w+instanceofObject$` | pending #1032 conversion |
| ward:java/big-integer-instantiation | expression | `text=^new(?:java\.math\.)?Big(?:Integer\|Decimal)\((?:"0\.?"\|"1"\|"10"\|0\|1\|10)\)$` | pending #1032 conversion |
| ward:java/bit-and-zz | expression | `text=^\(.*&\s*0\)\s*==\s*0$` | pending #1032 conversion |
| ward:java/bit-ior | expression | `text=^\(.*\\|\s*[1-9]\d*\)\s*==\s*0$` | pending #1032 conversion |
| ward:java/bit-signed-check | expression | `text=^\(\w+&\w+\)>0$` | pending #1032 conversion |
| ward:java/bit-signed-check-high-bit | expression | `text=^\(.*&\s*(0x80000000[lL]?\|0x8000000000000000[lL])\)\s*(<\s*0\|>=\s*0)$` | pending #1032 conversion |
| ward:java/boolean-get-method-name | methodDeclaration | `text=^booleanget[A-Z][\w$]*\(\)` | pending #1032 conversion |
| ward:java/broken-null-check | expression | `text=^(?:(\w+)==null&&\1\.\|(\w+)!=null\\|\\|\2\.)` | pending #1032 conversion |
| ward:java/bx-boxing-immediately-unboxed | expression | `text=^(new(Byte\|Short\|Integer\|Long\|Character\|Float\|Double\|Boolean)\(\|(Byte\|Short\|Integer\|Long\|C...` | pending #1032 conversion |
| ward:java/bx-boxing-immediately-unboxed-to-perform-coercion | expression | `text=^(?:(?:newInteger\(\|Integer\.valueOf\()(?:[^()]\|\([^()]*\))*\)\.(?!intValue)\w+Value\(\)\|(?:newLong...` | pending #1032 conversion |
| ward:java/bx-unboxing-immediately-reboxed | expression | `text=^(Byte\|Short\|Integer\|Long\|Character\|Float\|Double\|Boolean)\.valueOf\(.*\.(byte\|short\|int\|long...` | pending #1032 conversion |
| ward:java/c-style-array-declaration | variableDeclaratorId | `text=\]$` | pending #1032 conversion |
| ward:java/ci-confused-inheritance | classDeclaration | `text=[{;}]protected(?:[\w<>\[\],.?]+)(?:=\|;)` | pending #1032 conversion |
| ward:java/class-cast-exception-with-to-array | expression | `text=^\([\w.]+(?:\[\])+\)[\w.]+\.toArray\(\)$` | pending #1032 conversion |
| ward:java/cleartext-transport | expression | `text=^new(?:java\.net\.)?URL\("(?:http\|ftp)://(?!localhost\|127\.0\.0\.1\|\[::1\])[^"]*"\)$\|^(?:java\.net...` | pending #1032 conversion |
| ward:java/clone-method-must-be-public | methodDeclaration | `text=^[^({]*[^\W_]clone\(\)` | pending #1032 conversion |
| ward:java/clone-method-must-implement-cloneable | classDeclaration | `text=(?s)^(?![^{]*extends)(?!.*Cloneable)(?=.*[^\W_]clone\(\))` | pending #1032 conversion |
| ward:java/clone-method-return-type-must-match-class-name | methodDeclaration | `text=^(?:java\.lang\.)?Objectclone\(\)` | pending #1032 conversion |
| ward:java/cn-idiom | classDeclaration | `text=^(?=class[^{]*implements[^{]*Cloneable)(?!.*Objectclone\()` | pending #1032 conversion |
| ward:java/cn-idiom-no-super-call | methodDeclaration | `text=^(?!.*super\.clone\()[\w.]*[^\W_]clone\(\)(?:throws[\w.,]+)?\{` | pending #1032 conversion |
| ward:java/cn-implements-clone-but-not-cloneable | classDeclaration | `text=^(?![^{]*(?:Cloneable\|extends))class[^{]*\{.*Objectclone\(\)` | pending #1032 conversion |
| ward:java/cnt-rough-constant-value | literal | `text=^(?:3\.14(?:1[0-9]*)?\|2\.718[0-9]*)[dDfF]?$` | pending #1032 conversion |
| ward:java/co-compareto-results-min-value | statement | `text=^returnInteger\.MIN_VALUE;$; scope-text=^(?:@[\w.]+(?:\([^)]*\))?)*[^(@]*int(?:compareTo\|compare)\(` | pending #1032 conversion |
| ward:java/collapsible-if-statements | statement | `text=(?s)^if\s*\([^{]*\)\s*\{\s*if\s*\([^{]*\)\s*\{[^{}]*\}\s*\}$` | pending #1032 conversion |
| ward:java/comparing-this-with-null | expression | `text=^(?:this(==\|!=)null\|null(==\|!=)this)$` | pending #1032 conversion |
| ward:java/comparison-with-na-n | expression | `text=^(?:[\w.()]+\s*(?:==\|!=)\s*(?:java\.lang\.)?(?:Double\|Float)\.NaN\|(?:java\.lang\.)?(?:Double\|Float...` | pending #1032 conversion |
| ward:java/confusing-ternary | statement | `text=^if\((?:(?![^()&\|?]*(?:!=null\)\|null!=))[^()&\|?]*!=[^()&\|?]*\|![^()&\|?=]*)\)\{[^{}]*\}else(?!if)` | pending #1032 conversion |
| ward:java/consecutive-literal-appends | expression | `text=^[\w.]+\.append\((?:"[^"\\]*+(?:\\.[^"\\]*+)*+"\|\x27(?:[^\x27\\]\|\\.)*\x27\|-?\d+)\)\.append\((?:"[^...` | pending #1032 conversion |
| ward:java/constant-gcm-nonce | expression | `text=^new(?:javax\.crypto\.spec\.)?GCMParameterSpec\(\d+,(?:"[^"]*"\.getBytes\((?:[^()]\|\([^()]*\))*\)\|ne...` | pending #1032 conversion |
| ward:java/csrf-protection-disabled | expression | `text=^.*\.csrf\(\)\.disable\(\)$\|^.*\.csrf\((?:AbstractHttpConfigurer::disable\|\w+->\w+\.disable\(\))\)$;...` | pending #1032 conversion |
| ward:java/db-duplicate-branches | statement | `text=^if\(.+?\)(?:(\{.+\})else\1\|([^{}]+;)else\2)$` | pending #1032 conversion |
| ward:java/db-duplicate-switch-clauses | statement | `text=^switch\(.*case[^:;]+:([^:]+?;)case[^:;]+:\1` | pending #1032 conversion |
| ward:java/dc-doublecheck | statement>'if' | `text=^if\((\w+)==null\)\{synchronized\([^)]*\)\{if\(\1==null\)` | pending #1032 conversion |
| ward:java/dcn-nullpointer-exception | catchClause | `text=^catch\([^)]*NullPointerException` | pending #1032 conversion |
| ward:java/de-might-drop | catchClause | `text=^catch\((?:final)?(?:java\.lang\.)?(?:Exception\|Throwable)\w+\)\{\}$` | pending #1032 conversion |
| ward:java/de-might-ignore | catchClause | `text=^catch\([^()]*\)\{\}$` | pending #1032 conversion |
| ward:java/dead-exception | statement | `text=^new\s*[\w.]*(Exception\|Error\|Throwable)\s*\((?:[^;()]\|\([^;()]*\))*\)\s*;?$` | pending #1032 conversion |
| ward:java/dead-thread | statement | `text=^new(?:java\.lang\.)?Thread\((?:[^;()]\|\([^;()]*\))*\);?$` | pending #1032 conversion |
| ward:java/dereference-with-null-branch | expression | `text=^\((?:[^()?:]+\?null:[^()?:]+\|[^()?:]+\?[^()?:]+:null)\)\.\w+` | pending #1032 conversion |
| ward:java/discarded-postfix-expression | statement | `text=^(?<v>\w+)=\k<v>(?:\+\+\|--);?$` | pending #1032 conversion |
| ward:java/dl-synchronization-on-shared-constant | statement>'synchronized' | `text=^synchronized\("` | pending #1032 conversion |
| ward:java/dls-dead-local-increment-in-return | methodDeclaration | `text=(?:int\|long\|short\|byte\|char\|Integer\|Long)(\w+)[=;,)][\s\S]*return\1(?:\+\+\|--);` | pending #1032 conversion |
| ward:java/dls-dead-local-store-in-return | statement | `text=^return\w+(?:[-+*/%&\|^]\|<<\|>>>?)?=[^=]` | pending #1032 conversion |
| ward:java/dls-overwritten-increment | expression | `text=^(\w+)\s*=\s*\1\s*(\+\+\|--)$` | pending #1032 conversion |
| ward:java/dm-boolean-ctor | expression | `text=^new(java\.lang\.)?Boolean\(` | pending #1032 conversion |
| ward:java/dm-boxed-primitive-for-compare | expression | `text=^(new(Byte\|Short\|Integer\|Long\|Character\|Float\|Double\|Boolean)\(\|(Byte\|Short\|Integer\|Long\|C...` | pending #1032 conversion |
| ward:java/dm-boxed-primitive-for-parsing | expression | `text=^(?:Integer\|Long\|Short\|Byte\|Double\|Float\|Boolean)\.valueOf\(.*\)\.\w+Value\(\)$` | pending #1032 conversion |
| ward:java/dm-boxed-primitive-tostring | expression | `text=^(new(Byte\|Short\|Integer\|Long\|Character\|Float\|Double\|Boolean)\(\|(Byte\|Short\|Integer\|Long\|C...` | pending #1032 conversion |
| ward:java/dm-convert-case | expression | `text=^[\w.()\[\]]*\.(?:toLowerCase\|toUpperCase)\(\)$` | pending #1032 conversion |
| ward:java/dm-exit | expression | `text=^(System\.exit\|Runtime\.getRuntime\(\)\.(exit\|halt))\(` | pending #1032 conversion |
| ward:java/dm-fp-number-ctor | expression | `text=^new(java\.lang\.)?(Float\|Double)\(` | pending #1032 conversion |
| ward:java/dm-gc | expression | `text=^(System\|Runtime\.getRuntime\(\))\.gc\(\)$` | pending #1032 conversion |
| ward:java/dm-new-for-getclass | expression | `text=^new[\w.]+\(.*\)\.getClass\(\)$` | pending #1032 conversion |
| ward:java/dm-nextint-via-nextdouble | expression | `text=^\(int\)\(?[\w.]*\.nextDouble\(\)\*` | pending #1032 conversion |
| ward:java/dm-number-ctor | expression | `text=^new(java\.lang\.)?(Byte\|Short\|Integer\|Long\|Character)\(` | pending #1032 conversion |
| ward:java/dm-run-finalizers-on-exit | expression | `text=^(System\|Runtime(\.getRuntime\(\))?)\.runFinalizersOnExit\(` | pending #1032 conversion |
| ward:java/dm-string-ctor | expression | `text=^new(java\.lang\.)?String\("` | pending #1032 conversion |
| ward:java/dm-string-void-ctor | expression | `text=^new(java\.lang\.)?String\(\)$` | pending #1032 conversion |
| ward:java/dm-useless-thread | expression | `text=^new(java\.lang\.)?Thread\(\)$` | pending #1032 conversion |
| ward:java/dmi-bad-month | methodCall | `text=^set\(\s*(Calendar\.)?MONTH\s*,\s*12\s*\)$` | pending #1032 conversion |
| ward:java/dmi-bigdecimal-constructed-from-double | expression | `text=^new\s*(java\.math\.)?BigDecimal\(\s*-?(\d+\.\d*\|\.\d+)[dD]?\s*\)$` | pending #1032 conversion |
| ward:java/dmi-calling-next-from-hasnext | classBodyDeclaration | `text=^(?:@[\w.]+\|public\|final\|synchronized)*booleanhasNext\(\)[^{]*\{[\s\S]*(?:(?<![\w.])\|this\.)next\(` | pending #1032 conversion |
| ward:java/dmi-collection-of-urls | typeType | `text=^(java\.util\.)?\w*(Set\|Map)<(java\.net\.)?URL[,>]` | pending #1032 conversion |
| ward:java/dmi-constant-db-password | expression | `text=^[\w.]*getConnection\((?:[^()]\|\((?:[^()]\|\([^()]*\))*\))*,"[^"]+"\)$` | pending #1032 conversion |
| ward:java/dmi-empty-db-password | expression | `text=^[\w.]*getConnection\((?:[^()]\|\((?:[^()]\|\([^()]*\))*\))*,""\)$` | pending #1032 conversion |
| ward:java/dmi-hardcoded-absolute-filename | expression | `text=^new(?:java\.io\.)?(?:File\|FileReader\|FileWriter\|FileInputStream\|FileOutputStream\|RandomAccessFil...` | pending #1032 conversion |
| ward:java/dmi-invoking-tostring-on-anonymous-array | expression | `text=^new[\w.<>]+(\[\])+\s*\{[^}]*\}\.toString\(\)$` | pending #1032 conversion |
| ward:java/dmi-random-used-only-once | expression | `text=^newRandom\([^()]*\)\.next\w+\(` | pending #1032 conversion |
| ward:java/dmi-thread-passed-where-runnable-expected | expression | `text=^newThread\(newThread\(` | pending #1032 conversion |
| ward:java/dmi-useless-substring | expression | `text=^[\w.()\[\]]*\.substring\(0\)$` | pending #1032 conversion |
| ward:java/dmi-using-removeall-to-clear-collection | expression | `text=^(\w+)\.removeAll\(\1\)$` | pending #1032 conversion |
| ward:java/dmi-vacuous-self-collection-call | expression | `text=^(\w+)\.(containsAll\|removeAll\|retainAll)\(\s*\1\s*\)$` | pending #1032 conversion |
| ward:java/do-not-call-garbage-collection-explicitly | expression | `text=^(?:(?:java\.lang\.)?System\|Runtime\.getRuntime\(\))\.(?:gc\|runFinalization)\(\)$` | pending #1032 conversion |
| ward:java/do-not-extend-java-lang-error | typeType | `text=^(java\.lang\.)?Error$` | pending #1032 conversion |
| ward:java/do-not-extend-java-lang-throwable | typeType | `text=^(java\.lang\.)?Throwable$` | pending #1032 conversion |
| ward:java/do-not-hard-code-sd-card | literal | `text=^"/sdcard` | pending #1032 conversion |
| ward:java/do-not-throw-exception-in-finally | statement | `text=^throw` | pending #1032 conversion |
| ward:java/dont-use-float-type-for-loop-indices | forControl | `text=^(?:final)?float\w+[=,;]` | pending #1032 conversion |
| ward:java/double-brace-initialization | expression | `text=^new[^{"]*\(\s*\)\s*\{\s*\{` | pending #1032 conversion |
| ward:java/double-checked-locking | statement>'if' | `text=^if\((\w+)==null\)\{synchronized\(.*?\)\{if\(\1==null\)` | pending #1032 conversion |
| ward:java/dp-create-classloader-inside-do-privileged | expression | `text=^new(?:java\.net\.)?URLClassLoader\(` | pending #1032 conversion |
| ward:java/dp-do-inside-do-privileged | expression | `text=^[\w.()\[\]]*\.setAccessible\(true\)$` | pending #1032 conversion |
| ward:java/duplicate-map-keys | expression | `text=^(?:(?:com\.google\.common\.collect\.)?Immutable(?:Sorted\|Bi)?Map\|(?:java\.util\.)?Map)\.of\((?:[^,(...` | pending #1032 conversion |
| ward:java/duration-to-long-time-unit | expression | `text=^(?:[\w.]+\.)?\w+\((?:[^(),]+,)*?[\w.()]*\.(?:toMillis\(\),(?:[\w.]*\.)?TimeUnit\.(?!MILLISECONDS\b)\|...` | pending #1032 conversion |
| ward:java/e-sync-empty-sync | statement>'synchronized' | `text=^synchronized\([^)]*\)\{\}$` | pending #1032 conversion |
| ward:java/ec-null-arg | methodCall | `text=^equals\(\s*null\s*\)$` | pending #1032 conversion |
| ward:java/ecb-mode | expression | `text=^(?:javax\.crypto\.)?Cipher\.getInstance\("(?:[^"/]+/(?i:ECB)/[^"]*\|(?i:AES\|AES_128\|AES_192\|AES_25...` | pending #1032 conversion |
| ward:java/empty-finalizer | methodDeclaration | `text=^voidfinalize\(\)(?:throws[\w.,]+)?\{\}$` | pending #1032 conversion |
| ward:java/empty-statement | statement | `text=^;$` | pending #1032 conversion |
| ward:java/env-use-property-instead-of-env | expression | `text=^System\.getenv\("(HOME\|USER\|USERNAME\|TMP\|TEMP\|TMPDIR\|JAVA_HOME\|PWD)"\)$` | pending #1032 conversion |
| ward:java/eos-bad-end-of-stream-check | expression | `text=^\(\s*(byte\|char\|short)\s*\)\s*(?:[\w.\[\]]+\.)?read\w*\([^)]*\)\s*[!=]=\s*-1$` | pending #1032 conversion |
| ward:java/eq-abstract-self | classDeclaration | `text=^class(\w+)(?![\s\S]*booleanequals\((?:final)?Object\w+\))[\s\S]*booleanequals\((?:final)?\1\w+\)` | pending #1032 conversion |
| ward:java/eq-always-false | classBodyDeclaration | `text=booleanequals\(\s*(final)?Object\w+\)\s*\{\s*returnfalse;\s*\}` | pending #1032 conversion |
| ward:java/eq-always-true | classBodyDeclaration | `text=^(?:@\w+(?:\([^)]*\))?\|public\|protected\|private\|final\|static)*booleanequals\(\s*(final)?Object\w+...` | pending #1032 conversion |
| ward:java/eq-compareto-use-object-equals | classDeclaration | `text=^(?!.*booleanequals\()class[^{]*implements[^{]*Comparable<[^{]*\{.*intcompareTo\(` | pending #1032 conversion |
| ward:java/eq-comparing-class-names | classBodyDeclaration | `text=booleanequals\(\s*(final)?Object\w+\)[\s\S]*getClass\(\)\.getName\(\)` | pending #1032 conversion |
| ward:java/eq-dont-define-equals-for-enum | enumDeclaration | `text=booleanequals\(\s*(?!Object)[\w.<>\[\]]+\w+\s*\)` | pending #1032 conversion |
| ward:java/eq-getclass-and-class-constant | classDeclaration | `text=^class(\w+)[\s\S]*booleanequals\((?:final)?Object(\w+)\)[\s\S]*(?:(?:\2\.\|this\.)?getClass\(\)[=!]=\1...` | pending #1032 conversion |
| ward:java/eq-other-no-object | classBodyDeclaration | `text=booleanequals\(\s*(?:final)?+(?!(?:java\.lang\.)?Object)[\w.<>\[\]]+\w+\s*\); not-parent-text=booleane...` | pending #1032 conversion |
| ward:java/eq-self-use-object | classDeclaration | `text=^(?![\s\S]*booleanequals\((?:final)?Object)[\s\S]*booleanequals\((?:final)?(?!Object)[\w.<>]+\w+\)` | pending #1032 conversion |
| ward:java/eq-unusual | methodDeclaration | `text=(?s)^booleanequals\((?:final)?Object(\w+)\)\{(?!.*(?:instanceof\|getClass\(\|(?i:equals)\|(?i:compare)...` | pending #1032 conversion |
| ward:java/equals-na-n | expression | `text=^(?:[\w.()]+\s*(?:==\|!=)\s*(?:java\.lang\.)?(?:Double\|Float)\.NaN\|(?:java\.lang\.)?(?:Double\|Float...` | pending #1032 conversion |
| ward:java/equals-null | expression | `text=\.equals\(null\)$` | pending #1032 conversion |
| ward:java/equals-reference | methodDeclaration | `text=^booleanequals\((?:final)?(?:java\.lang\.)?Object(?<p>\w+)\)\{.*(?:this\.equals\|(?<![\w.])equals)\(\k...` | pending #1032 conversion |
| ward:java/extends-object | classDeclaration | `text=^class[\w$]+(?:<.*>)?extendsObject(?:implements\|permits\|\{)` | pending #1032 conversion |
| ward:java/fe-floating-point-equality | expression | `text=^(?:[\w.()]+(?:==\|!=)\d+\.\d+[fFdD]?\|\d+\.\d+[fFdD]?(?:==\|!=)[\w.()]+)$` | pending #1032 conversion |
| ward:java/fe-test-if-equal-to-not-a-number | expression | `text=[!=]=\s*(Double\|Float)\.NaN\b\|\b(Double\|Float)\.NaN\s*[!=]=` | pending #1032 conversion |
| ward:java/fi-empty | methodDeclaration | `text=^voidfinalize\(\)(throws[\w.,]+)?\{\}$` | pending #1032 conversion |
| ward:java/fi-explicit-invocation | expression | `text=^(?!super\.)[\w.()]+\.finalize\(\)$` | pending #1032 conversion |
| ward:java/fi-finalizer-nulls-fields | methodDeclaration | `text=^voidfinalize\(\)(throws[\w.,]+)?\{(?!((this\.)?\w+=null;)+\}$)(?=.*(this\.)?\w+=null;)` | pending #1032 conversion |
| ward:java/fi-finalizer-only-nulls-fields | methodDeclaration | `text=^voidfinalize\(\)(throws[\w.,]+)?\{((this\.)?\w+=null;)+\}$` | pending #1032 conversion |
| ward:java/fi-missing-super-call | methodDeclaration | `text=^voidfinalize\(\)(throws[\w.,]+)?\{(?!\})(?!.*super\.finalize\(\))` | pending #1032 conversion |
| ward:java/fi-nullify-super | methodDeclaration | `text=^voidfinalize\(\)(?:throws[\w.,]+)?\{\}$` | pending #1032 conversion |
| ward:java/fi-public-should-be-protected | methodDeclaration | `text=^voidfinalize\(\)` | pending #1032 conversion |
| ward:java/fi-useless | methodDeclaration | `text=^voidfinalize\(\)(throws[\w.,]+)?\{super\.finalize\(\);\}$` | pending #1032 conversion |
| ward:java/final-field-could-be-static | fieldDeclaration | `text=(?s)=\s*(?:"[^"\\]*+(?:\\.[^"\\]*+)*+"\|\x27[^\x27\\]*+(?:\\.[^\x27\\]*+)*+\x27\|-?\d[\w.]*\|true\|fal...` | pending #1032 conversion |
| ward:java/final-parameter-in-abstract-method | methodDeclaration,interfaceCommonBodyDeclaration | `text=\((?:[^()]*,)?final[^()]*\);$` | pending #1032 conversion |
| ward:java/finalize-does-not-call-super-finalize | methodDeclaration | `text=^voidfinalize\(\)(?:throws[\w.,]+)?\{(?!\})(?!(?s).*super\.finalize\(\);\}$)` | pending #1032 conversion |
| ward:java/finalize-only-calls-super-finalize | methodDeclaration | `text=^voidfinalize\(\)(?:throws[\w.,]+)?\{super\.finalize\(\);\}$` | pending #1032 conversion |
| ward:java/finalize-overloaded | methodDeclaration | `text=^[^({]*finalize\((?!\))` | pending #1032 conversion |
| ward:java/finalize-should-be-protected | methodDeclaration | `text=^voidfinalize\(\)` | pending #1032 conversion |
| ward:java/fl-floats-as-loop-counters | forControl | `text=^\(?(final)?(float\|double)[^:]*;` | pending #1032 conversion |
| ward:java/flogger-split-log-statement | localVariableDeclaration | `text==(?:[\w.]+\.)?at(?:Severe\|Warning\|Info\|Config\|Fine\|Finer\|Finest)\(\)(?:\.\w+\([^()]*\))*;?$` | pending #1032 conversion |
| ward:java/for-loop-should-be-while-loop | forControl | `text=^;[^;]+;$` | pending #1032 conversion |
| ward:java/fs-bad-date-format-flag-combo | expression | `text=^new(?:java\.text\.)?SimpleDateFormat\("[^"]*YYYY[^"]*M` | pending #1032 conversion |
| ward:java/fuzzy-equals-should-not-be-used-in-equals-method | methodDeclaration | `text=^booleanequals\((?:final)?(?:java\.lang\.)?Object\w+\)\{.*fuzzyEquals\(` | pending #1032 conversion |
| ward:java/get-class-on-class | expression | `text=^[\w.]+\.class\.getClass\(\)$` | pending #1032 conversion |
| ward:java/guice-assisted-inject-scoping | typeDeclaration | `text=^(?:@\w+(?:\.\w+)*(?:\([^()]*\))?\|public\|protected\|private\|abstract\|final\|static\|strictfp)*?@(?...` | pending #1032 conversion |
| ward:java/he-equals-use-hashcode | classDeclaration | `text=^(?!.*hashCode\(\))class.*booleanequals\(Object\w+\)` | pending #1032 conversion |
| ward:java/he-hashcode-no-equals | classDeclaration | `text=^(?!.*booleanequals\()class.*inthashCode\(\)` | pending #1032 conversion |
| ward:java/hostname-verification-disabled | expression | `text=^.*\.set(?:Default)?(?:SSL)?HostnameVerifier\((?:NoopHostnameVerifier\.INSTANCE\|(?:\w+\.)*ALLOW_ALL_H...` | pending #1032 conversion |
| ward:java/hrs-request-parameter-to-cookie | expression | `text=^new(?:javax\.servlet\.http\.\|jakarta\.servlet\.http\.)?Cookie\(.*\.getParameter\(.*\)\)$` | pending #1032 conversion |
| ward:java/hrs-request-parameter-to-http-header | expression | `text=^[\w.()]*\.(?:setHeader\|addHeader)\(.*\.getParameter\(.*\)\)$` | pending #1032 conversion |
| ward:java/hsc-huge-shared-string-constant | fieldDeclaration | `text=^String\w+="(?:[^"\\]\|\\.){200,}"` | pending #1032 conversion |
| ward:java/icast-questionable-unsigned-right-shift | expression | `text=^\((?:byte\|short)\)\(?\w+>>>\w+\)?$` | pending #1032 conversion |
| ward:java/idempotent-operations | expression | `text=^([\w.]+)(?:=\|&=\|\\|=\|&\|\\|)\1$` | pending #1032 conversion |
| ward:java/identical-conditional-branches | statement | `text=^if\([^()]*+(?:\([^()]*\)[^()]*+)*+\)\{(.*)\}else\{\1\}$` | pending #1032 conversion |
| ward:java/identity-binary-expression | expression | `text=^(?<v>[\w.]+)(?:&&\|\\|\\|\|&\|\\|\|\^\|-\|/\|%)\k<v>$` | pending #1032 conversion |
| ward:java/identity-cipher | expression | `text=^new(?:javax\.crypto\.)?NullCipher\(\)$` | pending #1032 conversion |
| ward:java/identity-hash-map-boxing | creator | `text=^IdentityHashMap<(?:Boolean\|Byte\|Character\|Short\|Integer\|Long\|Float\|Double)[,>]` | pending #1032 conversion |
| ward:java/iil-pattern-compile-in-loop | expression | `text=^(?:java\.util\.regex\.)?Pattern\.compile\(` | pending #1032 conversion |
| ward:java/iil-prepare-statement-in-loop | expression | `text=^[\w.]*\.prepareStatement\(` | pending #1032 conversion |
| ward:java/iio-inefficient-index-of | expression | `text=\.indexOf\("(?:[^"\\]\|\\.)"(?:,\w+)?\)$` | pending #1032 conversion |
| ward:java/iio-inefficient-last-index-of | expression | `text=\.lastIndexOf\("(?:[^"\\]\|\\.)"(?:,\w+)?\)$` | pending #1032 conversion |
| ward:java/iju-assert-method-invoked-from-run-method | classBodyDeclaration | `text=^(?:@\w+(?:\([^)]*\))?\|public\|protected\|private\|final\|static\|synchronized)*voidrun\(\s*\)(throws...` | pending #1032 conversion |
| ward:java/iju-bad-suite-method | classBodyDeclaration | `text=static(?!Testsuite\(\)\{)[\w.<>\[\]]+suite\s*\(\|suite\(\s*[\w.<>\[\]]+\w+` | pending #1032 conversion |
| ward:java/iju-no-tests | typeDeclaration | `text=^(?![\s\S]*voidtest\w*\s*\()[\s\S]*extends(junit\.framework\.)?TestCase\b` | pending #1032 conversion |
| ward:java/iju-setup-no-super | typeDeclaration | `text=extends(junit\.framework\.)?TestCase\b(?![\s\S]*super\.setUp\s*\()[\s\S]*voidsetUp\s*\(` | pending #1032 conversion |
| ward:java/iju-suite-not-static | classBodyDeclaration | `text=^(public\|protected\|private)?Testsuite\s*\(\s*\)` | pending #1032 conversion |
| ward:java/iju-teardown-no-super | typeDeclaration | `text=extends(junit\.framework\.)?TestCase\b(?![\s\S]*super\.tearDown\s*\()[\s\S]*voidtearDown\s*\(` | pending #1032 conversion |
| ward:java/il-container-added-to-itself | expression | `text=^(\w+)\.addAll\(\s*\1\s*\)$` | pending #1032 conversion |
| ward:java/illegal-token | statement | `text=^(?!assert)[A-Za-z_$][\w$]*:(?!:)` | pending #1032 conversion |
| ward:java/illegal-token-text | STRING_LITERAL,CHAR_LITERAL,TEXT_BLOCK | `text=[\t\x0B\f\x85\xA0\u1680\u2000-\u200A\u2028\u2029\u202F\u205F\u3000]\|\\u00(08\|09\|0[aA]\|0[cC]\|0[dD]...` | pending #1032 conversion |
| ward:java/im-bad-check-for-odd | expression | `text=^[\w.()\[\]]+%2(?:==1\|>0)$` | pending #1032 conversion |
| ward:java/im-multiplying-result-of-irem | expression | `text=^\([^()%]+%[^()]+\)\*[^*]` | pending #1032 conversion |
| ward:java/imse-dont-catch-imse | catchType | `text=(^\|[.\|])IllegalMonitorStateException($\|\\|)` | pending #1032 conversion |
| ward:java/inefficient-empty-string-check | expression | `text=^[\w.]+\.trim\(\)\.(?:isEmpty\(\)\|length\(\)(?:==0\|>0\|!=0))$` | pending #1032 conversion |
| ward:java/inject-more-than-one-scope-annotation-on-class | typeDeclaration | `text=^(?:@\w+(?:\.\w+)*(?:\([^()]*\))?\|public\|protected\|private\|abstract\|final\|static\|strictfp)*?@(?...` | pending #1032 conversion |
| ward:java/insecure-cookie | expression | `text=^.*\.(?:setSecure\|setHttpOnly)\(false\)$\|^(?:org\.springframework\.http\.)?ResponseCookie\..*\.(?:se...` | pending #1032 conversion |
| ward:java/insecure-crypto-iv | expression | `text=^new(?:javax\.crypto\.spec\.)?IvParameterSpec\((?:"[^"]*"\.getBytes\(\)\|new\w*\[\]\{)[^()]*+(?:\([^()...` | pending #1032 conversion |
| ward:java/insecure-random | expression | `text=^new(?:java\.util\.)?Random\((?:[^()]\|\([^()]*\))*\)$\|^(?:java\.lang\.)?Math\.random\(\)$` | pending #1032 conversion |
| ward:java/instantiation-to-get-class | expression | `text=^new[\w.<>]+\([^()]*\)\.getClass\(\)$` | pending #1032 conversion |
| ward:java/int-bad-rem-by-1 | expression | `text=^[\w.()\[\]]+%1[lL]?$` | pending #1032 conversion |
| ward:java/int-vacuous-bit-operation | expression | `text=^\w+(?:\\|0\|\^0\|<<0\|>>>?0\|&-1)[lL]?$` | pending #1032 conversion |
| ward:java/invalid-java-time-constant | expression | `text=^(?:LocalDate\.of\(\d+,(?:0\|1[3-9]\|[2-9]\d)(?:,\d+)?\)\|LocalDate\.of\(\d+,\d+,(?:0\|3[2-9]\|[4-9]\d...` | pending #1032 conversion |
| ward:java/io-appending-to-object-output-stream | expression | `text=^new(java\.io\.)?ObjectOutputStream\(\s*new\s*(java\.io\.)?FileOutputStream\([^)]*,\s*true\s*\)` | pending #1032 conversion |
| ward:java/it-no-such-element | classDeclaration | `text=^(?!.*(?:NoSuchElementException\|\w\.next\(\)))class[^{]*implements[^{]*Iterator<[^{]*\{.*next\(\)` | pending #1032 conversion |
| ward:java/ita-inefficient-to-array | expression | `text=\.toArray\(new[\w.]+\[\w+(?:\.\w+)*\.size\(\)\]\)$` | pending #1032 conversion |
| ward:java/j-unit-jupiter-test-no-private-modifier | classBodyDeclaration | `text=^@(?:org\.junit\.jupiter\.api\.)?(?:ParameterizedTest\|RepeatedTest\|TestFactory\|Test)(?:\([^()]*\))?...` | pending #1032 conversion |
| ward:java/j-unit-jupiter-test-should-be-package-private | classBodyDeclaration | `text=^@Test(\([^)]*\))?public` | pending #1032 conversion |
| ward:java/j-unit-spelling | classBodyDeclaration | `text=^(?:public\|protected\|final)*void(?!setUp\(\|tearDown\()(?i:setup\|teardown)\(\)` | pending #1032 conversion |
| ward:java/j-unit-static-suite | classBodyDeclaration | `text=^(?:(?![^({]*public)\|(?![^({]*static))[^({]*suite\(\)` | pending #1032 conversion |
| ward:java/j-unit-use-expected | statement | `text=^try\b[\s\S]*(?<![\w.])(?:(?:Assert\|Assertions)\.)?fail\s*\(` | pending #1032 conversion |
| ward:java/j-unit4-suites-should-use-suite-annotation | methodDeclaration | `text=^Testsuite\(` | pending #1032 conversion |
| ward:java/jua-dont-assert-instanceof-in-tests | expression | `text=^assertTrue\(.*instanceof` | pending #1032 conversion |
| ward:java/jwt-without-verification | expression | `text=^Jwts\.parser(?:Builder)?\(\)(?:\.\w+\((?:[^()]\|\([^()]*\))*\))*\.parse(?:Claims\|Plaintext)Jwt\((?:[...` | pending #1032 conversion |
| ward:java/labeled-statement | statement | `text=^\w+\s*:(?!:)` | pending #1032 conversion |
| ward:java/labelled-break-target | statement | `text=^[\w$]+:(?!for\(\|while\(\|do\{)` | pending #1032 conversion |
| ward:java/lambda-can-be-method-reference | lambdaExpression | `text=^(?:\(\)->(?!new[A-Z])[\w$.]+\(\)\|\(?([\w$]+)\)?->(?:(?!new[A-Z])[\w$.]+\(\1\)\|\1\.[\w$]+\(\)))$` | pending #1032 conversion |
| ward:java/lg-lost-logger-due-to-weak-reference | expression | `text=^(?:java\.util\.logging\.)?Logger\.getLogger\([^()]*\)\.(?:setLevel\|addHandler\|setUseParentHandlers)\(` | pending #1032 conversion |
| ward:java/linguistic-naming | methodDeclaration | `text=^void(?:get\|to)[A-Z]` | pending #1032 conversion |
| ward:java/literals-first-in-comparisons | expression | `text=^.+\.equals\("[^"]*"\)$` | pending #1032 conversion |
| ward:java/local-home-naming-convention | classDeclaration,interfaceDeclaration | `text=^(?:class\|interface)(?!(?:(?!extends\|implements)[\w$])*LocalHome(?:extends\|implements\|\{))[^{]*(?:...` | pending #1032 conversion |
| ward:java/local-interface-session-naming-convention | classDeclaration,interfaceDeclaration | `text=^(?:class\|interface)(?!(?:(?!extends\|implements)[\w$])*Local(?:extends\|implements\|\{))[^{]*(?:exte...` | pending #1032 conversion |
| ward:java/logic-inversion | expression | `text=(?s)^!\((?!\()(?!.*(&&\|\\|\\|\|instanceof)).*(==\|!=\|<=\|>=\|<\|>).*\)$` | pending #1032 conversion |
| ward:java/long-literal-ending-with-lowercase-l | literal | `text=^(0[xX][0-9a-fA-F_]+\|[0-9][0-9_]*)l$` | pending #1032 conversion |
| ward:java/long-literal-lower-case-suffix | literal | `text=^(0[xX][0-9a-fA-F_]+\|[0-9][0-9_]*)l$` | pending #1032 conversion |
| ward:java/loose-coupling | typeType | `text=^(java\.util\.)?(ArrayList\|LinkedList\|HashMap\|HashSet\|TreeMap\|TreeSet\|LinkedHashMap\|LinkedHashS...` | pending #1032 conversion |
| ward:java/mdb-and-session-bean-naming-convention | classDeclaration,interfaceDeclaration | `text=^(?:class\|interface)(?!(?:(?!extends\|implements)[\w$])*Bean(?:extends\|implements\|\{))[^{]*(?:exten...` | pending #1032 conversion |
| ward:java/me-enum-field-setter | methodDeclaration | `text=^voidset[A-Z]\w*\(` | pending #1032 conversion |
| ward:java/me-mutable-enum-field | fieldDeclaration | `text=.` | pending #1032 conversion |
| ward:java/mislabeled-android-string | expression | `text=^android\.R\.string\.(?:yes\|no)$` | pending #1032 conversion |
| ward:java/misleading-empty-varargs | expression | `text=^(?:java\.util\.)?Arrays\.asList\(\)$` | pending #1032 conversion |
| ward:java/misleading-escaped-space | literal | `text=^"""(?:[^\\]++\|\\[^s]\|\\s(?=[ \t]*(?:\r?\n\|""")))*+\\s(?![ \t]*(?:\r?\n\|"""))` | pending #1032 conversion |
| ward:java/misplaced-null-check | expression | `text=^(\w+)\.\w+\([^()]*\)(?:&&\1!=null\|\\|\\|\1==null)` | pending #1032 conversion |
| ward:java/missing-serial-version-uid | classDeclaration | `text=(?s)^(?!.*serialVersionUID)class\w+[^{]*implements[^{]*Serializable` | pending #1032 conversion |
| ward:java/missing-static-method-in-non-instantiatable-class | classDeclaration | `text=(?s)^class(\w+)[^{]*\{(?=.*private\1\()(?!.*static)(?!.*(?<!private)\1\(); not-parent-text=^(?:@(?:\w+...` | pending #1032 conversion |
| ward:java/missing-test-call | statement | `text=^(?!.*testEquals\(\))new(?:[\w.]*\.)?EqualsTester\(` | pending #1032 conversion |
| ward:java/misused-day-of-year | expression | `text=^(?:new(?:java\.text\.)?SimpleDateFormat\|(?:java\.time\.format\.)?DateTimeFormatter\.ofPattern)\("(?=...` | pending #1032 conversion |
| ward:java/misused-week-year | expression | `text=^(?:new(?:java\.text\.)?SimpleDateFormat\|(?:java\.time\.format\.)?DateTimeFormatter\.ofPattern)\("(?!...` | pending #1032 conversion |
| ward:java/mixed-descriptors | expression | `text=^(\w+)\.getDescriptor\(\)\.findFieldByNumber\((?!\1\.)(?:\w+\.)*\w+_FIELD_NUMBER\)$` | pending #1032 conversion |
| ward:java/modifying-collection-with-itself | expression | `text=^(?<v>(?:this\.)?\w+)\.(?:addAll\|removeAll\|retainAll\|containsAll)\(\k<v>\)$` | pending #1032 conversion |
| ward:java/ms-mutable-array | fieldDeclaration | `text=^[\w.]+\[\](?!\w+=(?:\{\}\|new[\w.]+\[0\]);)` | pending #1032 conversion |
| ward:java/ms-mutable-collection | fieldDeclaration | `text=^(?:java\.util\.)?(?:List\|Set\|Map\|Collection\|Queue\|Deque)(?:<.*>)?\w+=new` | pending #1032 conversion |
| ward:java/ms-mutable-collection-pkgprotect | fieldDeclaration | `text=^(?:java\.util\.)?(?:List\|Set\|Map\|Collection\|Queue\|Deque)(?:<.*>)?\w+=new` | pending #1032 conversion |
| ward:java/ms-mutable-hashtable | fieldDeclaration | `text=^(?:java\.util\.)?Hashtable[<A-Za-z_]` | pending #1032 conversion |
| ward:java/ms-ooi-pkgprotect | constDeclaration | `text=^(?:[\w.]+\[\]\|(?:java\.util\.)?(?:Hashtable\|ArrayList\|HashMap\|Vector)(?:<.*>)?\w)` | pending #1032 conversion |
| ward:java/ms-pkgprotect | fieldDeclaration | `text=^(?:[\w.]+\[\]\|(?:java\.util\.)?Hashtable[<A-Za-z_])` | pending #1032 conversion |
| ward:java/ms-should-be-final | fieldDeclaration | `text=^[\w.<>\[\],?]*[a-z\]>\d][A-Z][A-Z0-9_]*(?:=\|;)` | pending #1032 conversion |
| ward:java/n-copies-of-char | expression | `text=^(?:java\.util\.)?Collections\.nCopies\('(?:[^'\\]\|\\.)+',` | pending #1032 conversion |
| ward:java/nm-bad-equal | methodDeclaration | `text=^booleanequal\(Object\w+\)` | pending #1032 conversion |
| ward:java/nm-class-not-exception | classDeclaration | `text=^(?!class\w*extends)class\w*Exception(?:<[^{>]*>)?(?:implements[^{]*)?\{` | pending #1032 conversion |
| ward:java/nm-lcase-hashcode | methodDeclaration | `text=^(?:int\|Integer\|long)hashcode\(\)` | pending #1032 conversion |
| ward:java/nm-lcase-tostring | methodDeclaration | `text=^Stringtostring\(\)` | pending #1032 conversion |
| ward:java/nm-method-constructor-confusion | classDeclaration | `text=^class(\w+?)(?=(?:<[^{]*?>)?(?:extends\|implements\|permits\|\{))(?=[\s\S]*(?:[{};)]\|public\|protecte...` | pending #1032 conversion |
| ward:java/nm-same-simple-name-as-interface | classDeclaration,interfaceDeclaration | `text=^(?:class(\w+)(?:extends[\w.]+)?implements(?:[\w.]+,)*(?:\w+\.)+\1\|interface(\w+)extends(?:[\w.]+,)*(...` | pending #1032 conversion |
| ward:java/nm-same-simple-name-as-superclass | classDeclaration | `text=^class(\w+)extends(?:\w+\.)+\1(?![\w<])` | pending #1032 conversion |
| ward:java/nn-naked-notify | statement>'synchronized' | `text=^synchronized\([^)]*\)\{(?:\w+\.)?notify(?:All)?\(\);\}$` | pending #1032 conversion |
| ward:java/no-array-trailing-comma | arrayInitializer | `text=,\}$` | pending #1032 conversion |
| ward:java/no-can-ignore-return-value-on-classes | typeDeclaration | `text=^(?:@[\w.]+(?:\([^()]*\))?\|public\|protected\|private\|abstract\|final\|static\|sealed\|non-sealed\|s...` | pending #1032 conversion |
| ward:java/no-notify-not-notifyall | expression | `text=^(this\.)?notify\(\)$` | pending #1032 conversion |
| ward:java/no-standard-streams | expression | `text=^System\s*\.\s*(out\|err\|in)$` | pending #1032 conversion |
| ward:java/non-case-label-in-switch | switchBlockStatementGroup | `text=[;{}:](?!case\|default)\w+:` | pending #1032 conversion |
| ward:java/non-static-initializer | classBodyDeclaration | `text=^\{` | pending #1032 conversion |
| ward:java/np-boolean-return-null | methodDeclaration | `text=^(java\.lang\.)?Boolean\w+\([^)]*\)(?:throws[\w.,]+)?\{.*returnnull;` | pending #1032 conversion |
| ward:java/np-clone-could-return-null | methodDeclaration | `text=^[\w.]+clone\(\)(?:throws[\w.,]+)?\{.*returnnull;` | pending #1032 conversion |
| ward:java/np-dereference-of-readline-value | expression | `text=^[\w.]*readLine\(\)\.\w+\([^()]*\)$` | pending #1032 conversion |
| ward:java/np-equals-should-handle-null-argument | methodDeclaration | `text=^booleanequals\(Object(\w+)\)\{(?!.*(?:\1==null\|null==\1\|\1!=null\|\1instanceof\|Objects\.)).*\1\.(?...` | pending #1032 conversion |
| ward:java/np-immediate-dereference-of-readline | expression | `text=^[\w.()\[\]]*readLine\(\)\.\w+\([^()]*\)$` | pending #1032 conversion |
| ward:java/np-null-instanceof | expression | `text=^nullinstanceof` | pending #1032 conversion |
| ward:java/np-optional-return-null | methodDeclaration | `text=^(?:java\.util\.)?Optional(?:Int\|Long\|Double)?(?:<[^(]*>)?\w+\([^)]*\)(?:throws[\w.,]+)?\{.*returnnull;` | pending #1032 conversion |
| ward:java/np-tostring-could-return-null | methodDeclaration | `text=^(java\.lang\.)?StringtoString\(\)(?:throws[\w.,]+)?\{.*returnnull;` | pending #1032 conversion |
| ward:java/ns-dangerous-non-short-circuit | expression | `text=^(\w+)(?:!=null&\1[.(]\|==null\\|\1[.(])` | pending #1032 conversion |
| ward:java/ns-non-short-circuit | expression | `text=^[\w.()]+(?:==\|!=\|<=\|>=\|<\|>)[\w.()]+[&\|][\w.()]+(?:==\|!=\|<=\|>=\|<\|>)[\w.()]+$` | pending #1032 conversion |
| ward:java/null-ternary | localVariableDeclaration | `text=^(?:final)?(?:int\|long\|short\|byte\|char\|boolean\|float\|double)\w+=(?:\(\w+\))?\(*(?:[^?;()]\|\((?...` | pending #1032 conversion |
| ward:java/optimizable-to-array-call | methodCall | `text=^toArray\(new[\w.]+\[(?!0\])[^\]]+\]\)$` | pending #1032 conversion |
| ward:java/optional-of-redundant-method | expression | `text=^(?:java\.util\.)?Optional\.of\([^()]*+(?:\([^()]*\)[^()]*+)*+\)\.(?:isPresent\|isEmpty\|get\|orElse\|...` | pending #1032 conversion |
| ward:java/pa-public-array-attribute | fieldDeclaration | `text=^[\w.<>]+\[\]` | pending #1032 conversion |
| ward:java/pa-public-mutable-object-attribute | fieldDeclaration | `text=^(?:java\.util\.)?(?:ArrayList\|LinkedList\|HashMap\|TreeMap\|LinkedHashMap\|HashSet\|TreeSet\|LinkedH...` | pending #1032 conversion |
| ward:java/pa-public-primitive-attribute | fieldDeclaration | `text=^(?:int\|long\|short\|byte\|char\|boolean\|float\|double)\w` | pending #1032 conversion |
| ward:java/package-case | qualifiedName | `text=[A-Z]` | pending #1032 conversion |
| ward:java/parcelable-creator | typeDeclaration | `text=(?s)^(?:public\|protected\|private\|final\|static\|strictfp\|@\w+(?:\([^()]*\))?)*class\w+(?:<[^{]*>)?...` | pending #1032 conversion |
| ward:java/permissive-cors | expression | `text=^.*\.allowedOrigins\("\*"\)$\|^.*\.addAllowedOrigin\("\*"\)$\|^.*\.addAllowedOriginPattern\("\*"\)$\|^...` | pending #1032 conversion |
| ward:java/pi-do-not-reuse-public-identifiers-class-names | classDeclaration | `text=^class(?:Object\|String\|Integer\|Long\|Short\|Byte\|Boolean\|Character\|Double\|Float\|Number\|Math\|...` | pending #1032 conversion |
| ward:java/preconditions-invalid-placeholder | expression | `text=^(?:Preconditions\.)?check(?:Argument\|State\|NotNull)\([^",]*,"[^"]*%[^s%"]` | pending #1032 conversion |
| ward:java/primitive-wrapper-instantiation | creator | `text=^(new\s+)?(Boolean\|Byte\|Character\|Double\|Float\|Integer\|Long\|Short)\(` | pending #1032 conversion |
| ward:java/proper-clone-implementation | methodDeclaration | `text=^[^({]*[^\W_]clone\(\)(?!(?s).*super\.clone\(\))` | pending #1032 conversion |
| ward:java/ps-public-semaphores | methodDeclaration | `text=\{(?:[^{}]*[;{}])?(?:this\.)?(?:wait\|notify\|notifyAll)\(` | pending #1032 conversion |
| ward:java/pzla-prefer-zero-length-arrays | methodDeclaration | `text=^[\w.]+(?:<[^>]*>)?(?:\[\])+\w+\([^()]*+(?:\([^()]*\)[^()]*+)*+\)(?:throws[\w.,]+)?\{.*returnnull;` | pending #1032 conversion |
| ward:java/qba-questionable-boolean-assignment | statement | `text=^(?:if\|while)\(\w+=(?:true\|false)\)` | pending #1032 conversion |
| ward:java/qf-questionable-for-loop | statement>'for' | `text=^for\((?:int\|long)(\w+)=[^;]*;[^;]*;(?!\1(?:\+\+\|--\|[-+]=))\w+(?:\+\+\|--)` | pending #1032 conversion |
| ward:java/random-cast | expression | `text=^\((?:int\|long)\)(?:Math\.random\(\)\|\w+(?:\.\w+)*\.nextDouble\(\))$` | pending #1032 conversion |
| ward:java/random-mod-integer | expression | `text=^(?:\w+\.)+nextInt\(\)%[\w.]+(?:\(\))?$` | pending #1032 conversion |
| ward:java/rcn-redundant-comparison-two-null-values | expression | `text=^null(?:==\|!=)null$` | pending #1032 conversion |
| ward:java/rcn-redundant-nullcheck-of-nonnull-value | expression | `text=^(?:new[\w.<>]+\(.*\)\|"[^"]*"\|this)(?:==\|!=)null$` | pending #1032 conversion |
| ward:java/re-cant-use-file-separator-as-regular-expression | methodCall | `text=^(split\|replaceAll\|replaceFirst\|matches)\((?:java\.io\.)?File\.separator[,)]` | pending #1032 conversion |
| ward:java/re-possible-unintended-pattern | methodCall | `text=^(split\|replaceAll\|replaceFirst)\("(\.\|\\|)"[,)]` | pending #1032 conversion |
| ward:java/rec-catch-exception | statement | `text=^try\{(?:(?!throw\|new\|\()[\s\S])*?\}catch\((?:java\.lang\.)?Exception\w+\)` | pending #1032 conversion |
| ward:java/refers-to-dagger-codegen | importDeclaration | `text=^import(?:static)?(?:dagger\.(?:internal\|producers\.internal)\.\|[\w.]*\.\w+_(?:Factory\|MembersInjec...` | pending #1032 conversion |
| ward:java/reflc-reflection-may-increase-accessibility-of-class | expression | `text=^Class\.forName\([a-z]\w*\)$` | pending #1032 conversion |
| ward:java/reflf-reflection-may-increase-accessibility-of-field | expression | `text=^[\w.()\[\]]*\.getDeclaredField\([a-z]\w*\)$` | pending #1032 conversion |
| ward:java/remote-interface-naming-convention | classDeclaration,interfaceDeclaration | `text=^(?:class\|interface)(?=(?:(?!extends\|implements)[\w$])*(?:Session\|EJB\|Bean)(?:extends\|implements\...` | pending #1032 conversion |
| ward:java/remote-session-interface-naming-convention | classDeclaration,interfaceDeclaration | `text=^(?:class\|interface)(?!(?:(?!extends\|implements)[\w$])*Home(?:extends\|implements\|\{))[^{]*(?:exten...` | pending #1032 conversion |
| ward:java/replace-enumeration-with-iterator | typeType | `text=^(java\.util\.)?Enumeration(<\|$)` | pending #1032 conversion |
| ward:java/replace-hashtable-with-map | typeType,creator | `text=^(new\s+)?(java\.util\.)?Hashtable\b` | pending #1032 conversion |
| ward:java/replace-java-util-calendar | expression | `text=^(?:(?:java\.util\.)?Calendar\.getInstance\(\)\|new(?:java\.util\.)?GregorianCalendar\([^()]*\))$` | pending #1032 conversion |
| ward:java/replace-java-util-date | typeType,expression | `text=^(?:(?:java\.util\.)?Date\|new(?:java\.util\.)?Date\([^()]*\))$` | pending #1032 conversion |
| ward:java/replace-java-util-vector | typeType,creator | `text=^(new\s+)?(java\.util\.)?Vector\b; not-root-text=import(?!java\.util\.)[\w.]*\.Vector;` | pending #1032 conversion |
| ward:java/return-from-finally-block | statement | `text=^return` | pending #1032 conversion |
| ward:java/rp-c-repeated-conditional-test | expression,statement | `text=^([^\|&()"\x27]+)(?:\\|\\|\|&&)\1$\|^if\(([^()]+)\)[\s\S]*?elseif\(\2\)` | pending #1032 conversion |
| ward:java/rs-readobject-sync | classBodyDeclaration | `text=^(?:private\|public\|protected\|final\|static)*synchronized(?:private\|public\|protected\|final\|stati...` | pending #1032 conversion |
| ward:java/rsa-without-padding | expression | `text=^(?:javax\.crypto\.)?Cipher\.getInstance\("RSA/[^/"]*/NoPadding"\)$` | pending #1032 conversion |
| ward:java/rv-01-to-int | expression | `text=^\((int\|long\|byte\|short\|char)\)(?:[\w.()\[\]]*\.)?(Math\.random\|nextDouble\|nextFloat)\(\)$` | pending #1032 conversion |
| ward:java/rv-absolute-value-of-hashcode | expression | `text=^Math\.abs\((?:[\w.()\[\]]*\.)?hashCode\(\)\)$` | pending #1032 conversion |
| ward:java/rv-absolute-value-of-random-int | expression | `text=^Math\.abs\((?:[\w.()\[\]]*\.)?nextInt\(\)\)$` | pending #1032 conversion |
| ward:java/rv-check-compareto-for-specific-return-value | expression | `text=^[\w.()\[\]]*\.compareTo\w*\([^()]*\)(==\|!=)-?1$` | pending #1032 conversion |
| ward:java/rv-check-for-positive-indexof | expression | `text=^[\w.()\[\]]*indexOf\([^()]*\)>0$` | pending #1032 conversion |
| ward:java/rv-dont-just-null-check-readline | expression | `text=^[\w.()\[\]]*readLine\(\)!=null$` | pending #1032 conversion |
| ward:java/rv-exception-not-thrown | statement | `text=^new[\w.]*(Exception\|Error\|Throwable)\(.*\);$` | pending #1032 conversion |
| ward:java/rv-negating-result-of-compareto | expression | `text=^-[\w.()]*\.compareTo\([^()]*\)$` | pending #1032 conversion |
| ward:java/rv-rem-of-hashcode | expression | `text=^[\w.()\[\]]*hashCode\(\)%\w+$` | pending #1032 conversion |
| ward:java/rv-rem-of-random-int | expression | `text=^[\w.()\[\]]*nextInt\(\)%\w+$` | pending #1032 conversion |
| ward:java/sa-field-double-assignment | statement | `text=^this\.(\w+)=this\.\1=(?!=)` | pending #1032 conversion |
| ward:java/sa-field-self-assignment | expression | `text=^this\.(\w+)=this\.\1$` | pending #1032 conversion |
| ward:java/sa-field-self-comparison | expression | `text=^this\.(\w+)(==\|!=\|<=\|>=\|<\|>)this\.\1$` | pending #1032 conversion |
| ward:java/sa-field-self-computation | expression | `text=^this\.(\w+)(&\|\\|\|\^\|-\|/\|%)this\.\1$` | pending #1032 conversion |
| ward:java/sa-local-double-assignment | statement | `text=^(\w+)=\1=(?!=)` | pending #1032 conversion |
| ward:java/sa-local-self-assignment | statement | `text=^(\w+)=\1;$` | pending #1032 conversion |
| ward:java/sa-local-self-assignment-instead-of-field | expression | `text=^(\w+)=\1$` | pending #1032 conversion |
| ward:java/sa-local-self-comparison | expression | `text=^(\w+)(==\|!=\|<=\|>=\|<\|>)\1$` | pending #1032 conversion |
| ward:java/sa-local-self-computation | expression | `text=^(?!(?:true\|false)\b\|\d)(\w+)(&\|\\|\|\^\|-\|/\|%)\1$` | pending #1032 conversion |
| ward:java/sbsc-use-stringbuffer-concatenation | expression | `text=^\w+\+=.*"; not-scope-text=(?<![\w.])(?:byte\|short\|int\|long\|float\|double\|char\|Integer\|Long\|Do...` | pending #1032 conversion |
| ward:java/se-comparator-should-be-serializable | classDeclaration | `text=^class\w+(?:<[^{>]*>)?(?:extends[\w.<>,?]+)?implements(?![^{]*Serializable)[^{]*Comparator<` | pending #1032 conversion |
| ward:java/se-method-must-be-private | classBodyDeclaration | `text=^(?!private)(?:(?:public\|protected\|static\|final\|synchronized)+)?void(?:readObject\(ObjectInputStre...` | pending #1032 conversion |
| ward:java/se-no-serialversionid | classDeclaration | `text=^(?!.*serialVersionUID)class\w+(?:<[^{]*>)?(?:extends[\w.<>,?]+)?implements[^{]*Serializable` | pending #1032 conversion |
| ward:java/se-nonfinal-serialversionid | classBodyDeclaration | `text=^(?=.*static)(?!.*final)\w*serialVersionUID(=\|;)` | pending #1032 conversion |
| ward:java/se-nonlong-serialversionid | classBodyDeclaration | `text=^\w*(?<!long)serialVersionUID(=\|;)` | pending #1032 conversion |
| ward:java/se-nonstatic-serialversionid | classBodyDeclaration | `text=^(?!.*static)\w*serialVersionUID(=\|;)` | pending #1032 conversion |
| ward:java/se-prevent-ext-obj-overwrite | methodDeclaration | `text=^voidreadExternal\(` | pending #1032 conversion |
| ward:java/se-private-read-resolve-not-inherited | classDeclaration | `text=^class\w+[^{]*implements[^{]*Serializable[^{]*\{.*privateObjectreadResolve\(\)` | pending #1032 conversion |
| ward:java/se-read-resolve-is-static | classBodyDeclaration | `text=^(?:(?:public\|protected\|private\|final\|synchronized)+)?static(?:final\|synchronized)*ObjectreadReso...` | pending #1032 conversion |
| ward:java/se-read-resolve-must-return-object | classBodyDeclaration | `text=^(?!(?:private\|protected\|public\|final\|static)*(java\.lang\.)?ObjectreadResolve)(?:private\|protect...` | pending #1032 conversion |
| ward:java/self-assertion | expression | `text=^(?:(?:Assert\.)?assert(?:Equals\|Same)\((?<a>\w+),\k<a>\)\|(?:Truth\.)?assertThat\((?<b>\w+)\)\.is(?:...` | pending #1032 conversion |
| ward:java/self-assignment | statement | `text=^(?:this\.(?<a>\w+)=this\.\k<a>\|(?<b>\w+)=\k<b>);?$` | pending #1032 conversion |
| ward:java/self-comparison | expression | `text=^(?<v>\w+)(==\|<\|>\|<=\|>=)\k<v>$` | pending #1032 conversion |
| ward:java/self-equals | expression | `text=^(?<v>\w+)\.equals\(\k<v>\)$` | pending #1032 conversion |
| ward:java/sf-dead-store-due-to-switch-fallthrough | statement | `text=^switch\(.*?case[^:]*:(\w+)=(?!=)[^;]*;case[^:]*:\1=(?!=)` | pending #1032 conversion |
| ward:java/sf-dead-store-due-to-switch-fallthrough-to-throw | statement | `text=^switch\(.*?case[^:]*:(\w+)=(?!=)[^;]*;(?:case[^:]*\|default):throw` | pending #1032 conversion |
| ward:java/sic-threadlocal-deadly-embrace | classBodyDeclaration | `text=^(?:(?:public\|protected\|private\|final\|abstract)+)?class\w+extends(?:java\.lang\.)?ThreadLocal` | pending #1032 conversion |
| ward:java/simple-date-format-needs-locale | expression | `text=^new(?:java\.text\.)?SimpleDateFormat\((?:[^,()]\|\([^()]*\))*\)$` | pending #1032 conversion |
| ward:java/simplifiable-test-assertion | methodCall | `text=^(assertTrue\((?!.*(?:\\|\\|\|&&)).*(==\|!=)\|assertFalse\((?!.*(?:\\|\\|\|&&)).*(==\|!=)\|assertTrue\...` | pending #1032 conversion |
| ward:java/simplified-ternary | expression | `text=^[^?]*\?\s*(true\|false)\s*:\|^[^?]*\?[^:]*:\s*(true\|false)\s*$` | pending #1032 conversion |
| ward:java/simplify-boolean-return | statement | `text=^if\([^;]*\)\{?returntrue;\}?else\{?returnfalse;\}?$\|^if\([^;]*\)\{?returnfalse;\}?else\{?returntrue;...` | pending #1032 conversion |
| ward:java/simplify-conditional | expression | `text=^(\w+)!=null&&\1instanceof` | pending #1032 conversion |
| ward:java/sing-singleton-getter-not-synchronized | classDeclaration | `text=^class(\w+)[\s\S]*?(?<!synchronized)static(?!synchronized)\1getInstance\(\)\{if\(\w+==null\)(?!.{0,200...` | pending #1032 conversion |
| ward:java/sing-singleton-has-nonprivate-constructor | classDeclaration | `text=^class(\w+)(?=[\s\S]*static\1\w*[Ii]nstance\(\))(?=[\s\S]*(?:public(?:static\|final\|volatile)+\1\w+[=...` | pending #1032 conversion |
| ward:java/sing-singleton-implements-clone-method | classDeclaration | `text=^class(\w+)(?=[\s\S]*private\1\()(?=[\s\S]*static(?:final\|volatile)*\1\w+[=;])(?=[\s\S]*Objectclone\(\))` | pending #1032 conversion |
| ward:java/sing-singleton-implements-cloneable | classDeclaration | `text=^class(\w+)(?=[^{]*Cloneable)(?=[\s\S]*private\1\()(?=[\s\S]*static(?:final\|volatile)*\1\w+[=;])` | pending #1032 conversion |
| ward:java/sing-singleton-implements-serializable | classDeclaration | `text=^class(\w+)(?=[^{]*Serializable)(?=[\s\S]*private\1\()(?=[\s\S]*static(?:final\|volatile)*\1\w+[=;])(?...` | pending #1032 conversion |
| ward:java/singleton-class-returning-new-instance | methodDeclaration | `text=^[^({]*getInstance\(\)\{returnnew` | pending #1032 conversion |
| ward:java/sp-spin-on-field | statement>'while' | `text=^while\(!?[\w.]+\)(\{\}\|;)$` | pending #1032 conversion |
| ward:java/ss-should-be-static | fieldDeclaration | `text=^(?:int\|long\|short\|byte\|char\|boolean\|float\|double\|String)\w+=(?:-?[\d.]+[LlFfDd]?\|"[^"]*"\|tr...` | pending #1032 conversion |
| ward:java/static-iv | expression | `text=^new(?:javax\.crypto\.spec\.)?IvParameterSpec\((?:"[^"]*"\.getBytes\((?:[^()]\|\([^()]*\))*\)\|newbyte...` | pending #1032 conversion |
| ward:java/static-or-default-interface-method | interfaceBodyDeclaration | `text=^(?:@\w+(?:\([^()]*\))?\|public\|abstract\|strictfp)*(?:default\|static)(?!class\|interface\|enum\|rec...` | pending #1032 conversion |
| ward:java/stcal-static-calendar-instance | fieldDeclaration | `text=^(java\.util\.)?(Gregorian)?Calendar[a-z_]` | pending #1032 conversion |
| ward:java/stcal-static-simple-date-format-instance | fieldDeclaration | `text=^(java\.text\.)?(Simple)?DateFormat[a-z_]` | pending #1032 conversion |
| ward:java/sti-interrupted-on-currentthread | expression | `text=^Thread\.currentThread\(\)\.interrupted\(\)$` | pending #1032 conversion |
| ward:java/string-buffer-instantiation-with-char | expression | `text=^new(java\.lang\.)?StringBuffer\(\x27[^\x27]\x27\)$` | pending #1032 conversion |
| ward:java/string-builder-init-with-char | expression | `text=^new(java\.lang\.)?String(Builder\|Buffer)\(\x27[^\x27]\x27\)$` | pending #1032 conversion |
| ward:java/string-literal-equality | expression | `text=^"[^"\\]*+(?:\\.[^"\\]*+)*+"(?:==\|!=)\|(?:==\|!=)"[^"\\]*+(?:\\.[^"\\]*+)*+"$` | pending #1032 conversion |
| ward:java/suppress-warnings-deprecated | annotation | `text=^@SuppressWarnings\(.*"deprecated"` | pending #1032 conversion |
| ward:java/suspicious-octal-escape | literal | `text=\\[4-7][0-7][0-9]` | pending #1032 conversion |
| ward:java/sw-swing-methods-invoked-in-swing-thread | methodDeclaration | `text=^voidmain\(.*?\)(?:throws[\w.,]+)?\{(?!.*(?:invokeLater\|invokeAndWait\|SwingUtilities\|EventQueue)).*...` | pending #1032 conversion |
| ward:java/system-println | expression | `text=^System\.(out\|err)\.(print\|println\|printf)\(` | pending #1032 conversion |
| ward:java/test-class-without-test-cases | classDeclaration | `text=(?s)^(?!.*(?:@Test\|@ArchTest\|@ParameterizedTest\|@RepeatedTest\|@TestFactory\|@Nested\|voidtest\w*\(...` | pending #1032 conversion |
| ward:java/test-exception-checker | annotation | `text=^@(?:org\.junit\.)?Test\((?:[^()]*,)?expected=` | pending #1032 conversion |
| ward:java/thread-builder-name-with-placeholder | expression | `text=^Thread\.of(?:Virtual\|Platform)\(\)(?:\.\w+\([^()]*\))*\.name\("[^"]*%[^"]*"\)$` | pending #1032 conversion |
| ward:java/throw-null | statement | `text=^throw\s*null;?$` | pending #1032 conversion |
| ward:java/throws-method-throws-clause-basic-exception | qualifiedNameList | `text=(^\|,)(java\.lang\.)?Exception(,\|$)` | pending #1032 conversion |
| ward:java/throws-method-throws-clause-throwable | qualifiedNameList | `text=(^\|,)(java\.lang\.)?Throwable(,\|$)` | pending #1032 conversion |
| ward:java/throws-method-throws-runtimeexception | qualifiedNameList | `text=(^\|,)(java\.lang\.)?RuntimeException(,\|$)` | pending #1032 conversion |
| ward:java/too-few-branches-for-switch | statement>'switch' | `text=^switch\((?=.*(?<=[{;}])(?:case\|default)(?![A-Za-z_$]))(?:(?!(?<=[{;}])(?:case\|default)(?![A-Za-z_$]...` | pending #1032 conversion |
| ward:java/trust-all-certificates | expression | `text=^(?:new(?:\w+\.)*(?:TrustAllStrategy\|TrustSelfSignedStrategy)\(\)\|(?:\w+\.)*(?:TrustAllStrategy\|Ins...` | pending #1032 conversion |
| ward:java/try-fail-throwable | statement | `text=^try\{(?:.*;)?(?:Assert\.)?fail\([^;]*\);\}catch\((?:final)?(?:java\.lang\.)?Throwable\w+\)` | pending #1032 conversion |
| ward:java/uc-useless-object-stack | statement | `text=^new(?:java\.util\.)?(?:ArrayList\|LinkedList\|HashSet\|LinkedHashSet\|TreeSet\|HashMap\|LinkedHashMap...` | pending #1032 conversion |
| ward:java/ucf-useless-control-flow | statement | `text=^if\(.*\)(?:\{\}\|;)$` | pending #1032 conversion |
| ward:java/ucf-useless-control-flow-next-line | statement | `text=^if\([^;]*\);$` | pending #1032 conversion |
| ward:java/ui-inheritance-unsafe-getresource | expression | `text=^getClass\(\)\.getResource(AsStream)?\(` | pending #1032 conversion |
| ward:java/ul-unreleased-lock | methodDeclaration | `text=^(?!.*\.unlock\(\)).*\.lock\(\)` | pending #1032 conversion |
| ward:java/ul-unreleased-lock-exception-path | methodDeclaration | `text=^(?!.*finally\{[^}]*\.unlock\(\)).*\.lock\(\).*\.unlock\(\)` | pending #1032 conversion |
| ward:java/um-unnecessary-math | expression | `text=^Math\.(ceil\|floor\|rint\|sqrt\|exp\|log\|sin\|cos\|tan)\(-?\d+(\.\d*)?[dDfF]?\)$` | pending #1032 conversion |
| ward:java/unauthenticated-cbc | expression | `text=^(?:javax\.crypto\.)?Cipher\.getInstance\("[^"/]+/(?i:CBC)/(?i:PKCS5Padding\|PKCS7Padding\|ISO10126Pad...` | pending #1032 conversion |
| ward:java/unconditional-if-statement | statement | `text=^if\((?:true\|false)\)` | pending #1032 conversion |
| ward:java/unicode-directionality-characters | literal | `text=[\x{202A}-\x{202E}\x{2066}-\x{2069}]` | pending #1032 conversion |
| ward:java/unicode-in-code | identifier | `text=[^\x00-\x7F]` | pending #1032 conversion |
| ward:java/unit-test-assertions-should-include-message | methodCall | `text=^(assertTrue\|assertFalse\|assertNull\|assertNotNull)\([^,]*\)$\|^(assertEquals\|assertNotEquals\|asse...` | pending #1032 conversion |
| ward:java/unnecessary-annotation-value-element | annotation | `text=^@[\w$.]+\(value=(?:[^,(){}]\|\([^()]*\)\|\{[^{}]*\})*\)$` | pending #1032 conversion |
| ward:java/unnecessary-block | statement | `text=^\{` | pending #1032 conversion |
| ward:java/unnecessary-boolean-assertion | methodCall | `text=^(?:assertTrue\|assertFalse)\((?:true\|false)(?:,.*)?\)$` | pending #1032 conversion |
| ward:java/unnecessary-boxing | localVariableDeclaration,fieldDeclaration | `text=^(?:int[\w$]+=Integer\.valueOf\([^;]*\)\|Integer[\w$]+=Integer\.valueOf\((?:-?[0-9][\w.]*\|\x27[^\x27]...` | pending #1032 conversion |
| ward:java/unnecessary-case-change | expression | `text=^[\w.]+\.(?:toLowerCase\|toUpperCase)\(\)\.equals\([^()]*\)$` | pending #1032 conversion |
| ward:java/unnecessary-cast | expression | `text=^(?:\(int\)-?[0-9]+\|\(long\)-?[0-9]+[lL]\|\(double\)-?[0-9]*\.[0-9]+\|\(float\)-?[0-9.]+[fF]\|\(char\...` | pending #1032 conversion |
| ward:java/unnecessary-conversion-temporary | expression | `text=^(?:(?:java\.lang\.)?(?:Integer\|Long\|Short\|Byte\|Double\|Float\|Boolean\|Character)\.valueOf\([^()]...` | pending #1032 conversion |
| ward:java/unnecessary-return | methodBody | `text=[;{}]return;\}$` | pending #1032 conversion |
| ward:java/unsafe-deserialization-settings | expression | `text=^.*\.enableDefaultTyping\((?:(?:\w+\.)*DefaultTyping\.\w+(?:,[^()]*)?)?\)$\|^.*\.(?:enable\|activate)D...` | pending #1032 conversion |
| ward:java/unsupported-jdk-api-usage | importDeclaration | `text=^import(?:static)?(?:sun\|jdk\.internal)\.` | pending #1032 conversion |
| ward:java/unsynchronized-static-formatter | fieldDeclaration | `text=^(?:java\.text\.)?(?:SimpleDateFormat\|DateFormat\|DecimalFormat\|NumberFormat\|MessageFormat\|ChoiceF...` | pending #1032 conversion |
| ward:java/unused-anonymous-class | statement | `text=(?s)^new[\w.<>,?]+\([^;]*\)\{(?!\{).*\};?$` | pending #1032 conversion |
| ward:java/unused-null-check-in-equals | expression | `text=^(\w+)!=null&&[\w.]+\.equals\(\1\)$` | pending #1032 conversion |
| ward:java/upper-ell | integerLiteral | `text=l$` | pending #1032 conversion |
| ward:java/use-arrays-as-list | statement>'for' | `text=^for\(int(\w+)=0;\1<\w+\.length;(?:\1\+\+\|\+\+\1\|\1\+=1)\)\{?\w+\.add\(\w+\[\1\]\);\}?$` | pending #1032 conversion |
| ward:java/use-collection-is-empty | expression | `text=^[\w.]+\.size\(\)\s*(==\s*0\|!=\s*0\|>\s*0\|>=\s*1\|<\s*1\|<=\s*0)$` | pending #1032 conversion |
| ward:java/use-diamond-operator | localVariableDeclaration,fieldDeclaration | `text=^(?!var)[^=]*=new[\w$.]+<[^<>=]+(?:<[^<>]*>)*[^<>=]*>\((?:[^(){]\|\([^()]*\))*\)(?!\{)` | pending #1032 conversion |
| ward:java/use-equals-to-compare-strings | expression | `text=^[\w.()]+(?:==\|!=)"[^"]*"$\|^"[^"]*"(?:==\|!=)[\w.()]+$` | pending #1032 conversion |
| ward:java/use-locale-with-case-conversions | methodCall | `text=^(?:toLowerCase\|toUpperCase)\(\)$` | pending #1032 conversion |
| ward:java/use-notify-all-instead-of-notify | methodCall | `text=^notify\(\)$` | pending #1032 conversion |
| ward:java/use-proper-class-loader | methodCall | `text=^getClassLoader\(\)$` | pending #1032 conversion |
| ward:java/use-short-array-initializer | arrayCreatorRest | `text=^\[\]+\{` | pending #1032 conversion |
| ward:java/use-standard-charsets | literal | `text=^"(UTF-8\|UTF8\|ISO-8859-1\|US-ASCII\|UTF-16\|UTF-16BE\|UTF-16LE)"$` | pending #1032 conversion |
| ward:java/use-string-buffer-for-string-appends | statement | `text=^[\w.]+\+="[^"\\]*+(?:\\.[^"\\]*+)*+";$` | pending #1032 conversion |
| ward:java/use-string-buffer-length | expression | `text=^[\w.]+\.toString\(\)\.(?:length\(\)\|equals\(""\))$` | pending #1032 conversion |
| ward:java/use-underscores-in-numeric-literals | integerLiteral,floatLiteral | `text=^[0-9]{5,}` | pending #1032 conversion |
| ward:java/useless-overriding-method | methodDeclaration | `text=(?s)^(?![^{]*@)[^{(]*?(\w+)\([^)]*\)[^{]*\{(?:return)?super\.\1\([^)]*\);?\}$` | pending #1032 conversion |
| ward:java/useless-string-value-of | expression | `text=^(?:"[^"\\]*+(?:\\.[^"\\]*+)*+"\|[\w.]+)\+String\.valueOf\([^()]*+(?:\([^()]*\)[^()]*+)*+\)$` | pending #1032 conversion |
| ward:java/va-format-string-uses-newline | expression | `text=^(?:[\w.]+\.)?(?:format\|printf\|formatted)\("[^"]*\\n` | pending #1032 conversion |
| ward:java/var-type-name | classDeclaration,interfaceDeclaration,enumDeclaration,recordDeclaration | `text=^(?:class\|interface\|enum\|record)var(?:[<({]\|extends\|implements\|permits)` | pending #1032 conversion |
| ward:java/vo-volatile-reference-to-array | fieldDeclaration | `text=^[\w.<>]+\[\]` | pending #1032 conversion |
| ward:java/weak-cipher | expression | `text=^(?:javax\.crypto\.)?(?:Cipher\|KeyGenerator\|SecretKeyFactory)\.getInstance\("(?i:DES\|DESede\|Triple...` | pending #1032 conversion |
| ward:java/weak-hash | expression | `text=^(?:java\.security\.)?MessageDigest\.getInstance\("(?i:MD2\|MD4\|MD5\|SHA-?1)"(?:,[^()]*)?\)$\|^(?:org...` | pending #1032 conversion |
| ward:java/weak-key-size | expression | `text=^\w+\.initialize\((?:512\|768\|1024\|1536)(?:,[^()]*)?\)$\|^new(?:java\.security\.spec\.)?RSAKeyGenPar...` | pending #1032 conversion |
| ward:java/weak-tls-protocol | expression | `text=^(?:javax\.net\.ssl\.)?SSLContext\.getInstance\("(?:SSL\|SSLv2\|SSLv3\|TLSv1\|TLSv1\.1)"(?:,[^()]*)?\)...` | pending #1032 conversion |
| ward:java/while-loop-with-literal-boolean | statement | `text=(?s)^(?:while\s*\(\s*false\s*\)\|do\s*\{.*\}\s*while\s*\(\s*(?:true\|false)\s*\)\s*;$)` | pending #1032 conversion |
| ward:java/wl-using-getclass-rather-than-class-literal | statement>'synchronized' | `text=^synchronized\((this\.)?getClass\(\)\)` | pending #1032 conversion |
| ward:java/wmi-wrong-map-iterator | statement>'for' | `text=^for\(.+:(\w+)\.keySet\(\)\)\{.*\1\.get\(` | pending #1032 conversion |
| ward:java/ws-writeobject-sync | classBodyDeclaration | `text=^(?:private\|public\|protected\|final\|static)*synchronized(?:private\|public\|protected\|final\|stati...` | pending #1032 conversion |
| ward:java/xfb-xml-factory-bypass | expression | `text=^new[\w.]*(?:ParserFactoryImpl\|BuilderFactoryImpl\|TransformerFactoryImpl\|InputFactoryImpl)\(` | pending #1032 conversion |
| ward:java/xml-external-entities | expression | `text=^.*\.setFeature\("http://xml\.org/sax/features/external-(?:general\|parameter)-entities",true\)$\|^.*\...` | pending #1032 conversion |
| ward:java/xor-power | expression | `text=^(?:2\|10)\^\d+$` | pending #1032 conversion |
| ward:java/zone-id-of-z | expression | `text=^ZoneId\.of\("Z"\)$` | pending #1032 conversion |

### kotlin

| rule | node kinds | text regexes | plan |
|---|---|---|---|
| ward:kotlin/array-primitive | type | `text=^Array<(Int\|Long\|Short\|Byte\|Char\|Double\|Float\|Boolean)>$` | pending #1032 conversion |
| ward:kotlin/double-mutability-for-collection | propertyDeclaration | `text=^(?:(?:override\|open\|final\|public)\s*)*val\w*?\s*(:\s*(MutableList\|MutableMap\|MutableSet\|ArrayLi...` | pending #1032 conversion |
| ward:kotlin/equals-always-returns-true-or-false | functionDeclaration | `text=funequals\s*\([^)]*\)\s*(:\s*Boolean\s*)?(\{\s*(return\s*)?(true\|false)\s*\}\|=\s*(true\|false)\s*$)` | pending #1032 conversion |
| ward:kotlin/equals-null-call | postfixUnaryExpression | `text=^(?!return\|throw)[^={};]*?\.equals\s*\(\s*null\s*\)` | pending #1032 conversion |
| ward:kotlin/exception-raised-in-unexpected-location | functionDeclaration | `text=^(?:@\w+(?:\([^)]*\))?)*[a-z]*fun(?:equals\|finalize\|hashCode\|toString)\([^)]*\)[^{=]*[{=][\s\S]*throw` | pending #1032 conversion |
| ward:kotlin/explicit-garbage-collection-call | postfixUnaryExpression | `text=^(System\s*\.\s*gc\|Runtime\s*\.\s*getRuntime\s*\(\s*\)\s*\.\s*gc)\s*\(\s*\)$` | pending #1032 conversion |
| ward:kotlin/explicit-it-lambda-parameter | functionLiteral | `text=^\{\s*(?:it\s*(?::[^->,]*)?\|(?:[^->,]+,\s*)+it\s*(?::[^->,]*)?(?:,[^->]*)?)->` | pending #1032 conversion |
| ward:kotlin/for-each-on-range | postfixUnaryExpression | `text=^\([^()]*(\.\.\|until\|downTo)[^()]*\)\s*\.\s*forEach\b` | pending #1032 conversion |
| ward:kotlin/forbidden-void | simpleUserType | `text=^Void$` | pending #1032 conversion |
| ward:kotlin/function-only-returning-constant | functionDeclaration | `text=^(?:@\w+)*(?:(?:private\|internal\|public\|protected\|final\|inline\|external\|suspend)\s*)*fun\s*(?:<...` | pending #1032 conversion |
| ward:kotlin/global-coroutine-usage | postfixUnaryExpression | `text=^GlobalScope\.` | pending #1032 conversion |
| ward:kotlin/illegal-catch | catchBlock | `not-previous-text=^catch\s*\(\s*(\w+)\s*:\s*(?:[\w.]+\.)?CancellationException\s*\)\s*\{[\s\S]*\bthrow\s*\1...` | pending #1032 conversion |
| ward:kotlin/illegal-token-text | LineStrText,CharacterLiteral | `text=[\t\x0B\f\x85\xA0  -     　]` | pending #1032 conversion |
| ward:kotlin/inject-dispatcher | postfixUnaryExpression | `not-ancestor-text=^(?:(?:@[\w.]+(?:\([^)]*\))?\|\w+)\s+)*@(?:\w+\.)*Provides\b; text=^Dispatchers\s*\.\s*(I...` | pending #1032 conversion |
| ward:kotlin/instance-of-check-for-exception | catchBlock | `text=^catch\s*\(\s*(\w+)\s*:[^)]*\)\s*\{[\s\S]*(?:(?<![A-Za-z0-9_.])\1!?is[A-Z]\|when\(\1\)\{[^}]*is[A-Z])` | pending #1032 conversion |
| ward:kotlin/iterator-has-next-calls-next-method | functionDeclaration | `text=funhasNext\s*\(\s*\)\s*(:\s*Boolean\s*)?\{[^}]*next\s*\(` | pending #1032 conversion |
| ward:kotlin/iterator-not-throwing-no-such-element-exception | functionDeclaration | `text=^[^{=]*?overridefunnext\s*\(\s*\)(?![\s\S]*(?:NoSuchElementException\|\.next\(\)))` | pending #1032 conversion |
| ward:kotlin/labeled-expression | LabelDefinition,RETURN_AT,CONTINUE_AT,BREAK_AT | `text=^(?!(?:this\|super)@)` | pending #1032 conversion |
| ward:kotlin/lateinit-usage | propertyDeclaration | `text=^(?:(?:private\|internal\|protected\|public\|override\|open)\s*)*lateinit` | pending #1032 conversion |
| ward:kotlin/no-finalizer | functionDeclaration | `text=^[^{=]*?fun\s*finalize\s*\(\s*\)` | pending #1032 conversion |
| ward:kotlin/not-implemented-declaration | postfixUnaryExpression | `text=^(TODO\(\|throw\s*NotImplementedError\b)` | pending #1032 conversion |
| ward:kotlin/object-extends-throwable | objectDeclaration | `text=^object\w*:(?:[\w.]+\.)?(\w*Exception\|\w*Error\|Throwable)\(` | pending #1032 conversion |
| ward:kotlin/object-literal-to-lambda | objectLiteral | `text=^object\s*:\s*(?:Runnable\|Callable\|Comparator\|ThreadFactory\|Supplier\|Consumer\|Predicate\|Functio...` | pending #1032 conversion |
| ward:kotlin/optional-abstract-keyword | classDeclaration | `text=^(?:@\w+)*(?:(?:public\|private\|protected\|internal)\s*)?abstract\s*interface` | pending #1032 conversion |
| ward:kotlin/print-stack-trace | postfixUnaryExpression | `text=^printStackTrace\s*\(\s*\)$` | pending #1032 conversion |
| ward:kotlin/redundant-higher-order-map-usage | postfixUnaryExpression | `text=^(?!\w*(?:[Mm]ap\|entries))\w+\.map\{\s*(?:it\|(\w+)\s*->\s*\1)\s*\}$` | pending #1032 conversion |
| ward:kotlin/return-from-finally | jumpExpression | `text=^return` | pending #1032 conversion |
| ward:kotlin/safe-cast | ifExpression | `text=^if\s*\(\s*(\w+)\s*(?:is\s*[^)]+\)\s*\{?\s*\1\s*\}?\s*else\s*\{?\s*null\|!is\s*[^)]+\)\s*\{?\s*null\s*...` | pending #1032 conversion |
| ward:kotlin/serial-version-uid-in-serializable-class | classDeclaration,objectDeclaration | `text=^(?![\s\S]*serialVersionUID)(?:@\w+(?:\([^)]*\))?\s*)*(?:(?:public\|private\|protected\|internal\|data...` | pending #1032 conversion |
| ward:kotlin/sleep-instead-of-delay | functionDeclaration | `text=suspendfun[\s\S]*Thread\.sleep\(` | pending #1032 conversion |
| ward:kotlin/suspend-fun-with-coroutine-scope-receiver | functionDeclaration | `text=suspendfun(?:<[^>]*>)?(?:[\w.]+\.)?CoroutineScope\.` | pending #1032 conversion |
| ward:kotlin/suspend-fun-with-flow-return-type | type | `text=^(?:[\w.]+\.)?Flow<; parent-text=^[^{=]*suspendfun; not-previous-text=[^:]` | pending #1032 conversion |
| ward:kotlin/swallowed-exception | catchBlock | `text=^catch\s*\(\s*(?!_\|ignore\|expected)(\w+)\s*:\s*(?!(?:InterruptedException\|MalformedURLException\|Nu...` | pending #1032 conversion |
| ward:kotlin/throwing-exception-from-finally | jumpExpression | `text=^throw` | pending #1032 conversion |
| ward:kotlin/throwing-exceptions-without-message-or-cause | postfixUnaryExpression | `text=^(?:throw\s*)?(?:ArrayIndexOutOfBoundsException\|Exception\|IllegalArgumentException\|IllegalMonitorSt...` | pending #1032 conversion |
| ward:kotlin/throwing-new-instance-of-same-exception | catchBlock | `text=^catch\s*\(\s*(\w+)\s*:\s*(\w+)\s*\)\s*\{[\s\S]*throw\2\(\1\)` | pending #1032 conversion |
| ward:kotlin/unnecessary-abstract-class | classDeclaration | `text=^(?:@\w+)*(?:(?:public\|private\|protected\|internal)\s*)?abstract\s*class\s*\w+\s*(?:\(\s*\))?\s*\{(?...` | pending #1032 conversion |
| ward:kotlin/unnecessary-filter | postfixUnaryExpression | `text=\.filter\s*\{[^{}]*\}\s*\.(?:size\|count\s*\(\s*\)\|isEmpty\s*\(\s*\)\|isNotEmpty\s*\(\s*\))$` | pending #1032 conversion |
| ward:kotlin/unnecessary-inheritance | classDeclaration,objectDeclaration | `text=^[^{]*[:,]\s*(?:Any\|Object)\(\)` | pending #1032 conversion |
| ward:kotlin/unnecessary-temporary-instantiation | postfixUnaryExpression | `text=^(?:Integer\|Long\|Short\|Byte\|Double\|Float\|Boolean\|Character)\([^()]*\)\.toString\(\)$` | pending #1032 conversion |
| ward:kotlin/use-any-or-none-instead-of-find | equalityComparison | `text=\.(?:find\|firstOrNull\|lastOrNull)\s*(?:\{[^{}]*\}\|\([^()]*\))?\s*[!=]=\s*null` | pending #1032 conversion |
| ward:kotlin/use-array-literals-in-annotations | valueArgument | `text=^(?:\w+\s*=\s*)?\w*arrayOf\s*\(` | pending #1032 conversion |
| ward:kotlin/use-check-not-null | postfixUnaryExpression | `text=\bcheck\s*\(\s*[\w.]+\s*!=\s*null\s*\)` | pending #1032 conversion |
| ward:kotlin/use-check-or-error | jumpExpression | `text=^throw\s*IllegalStateException\s*\(\s*(?:"[^"]*"\s*)?\)$` | pending #1032 conversion |
| ward:kotlin/use-is-null-or-empty | disjunction | `text=^(\w+)\s*==\s*null\s*\\|\\|\s*\1\s*\.\s*(?:isEmpty\s*\(\s*\)\|size\s*==\s*0\|length\s*==\s*0)$` | pending #1032 conversion |
| ward:kotlin/use-or-empty | elvisExpression | `text=\?:\s*(?:(?:emptyList\|emptySet\|emptyMap\|emptySequence\|listOf\|setOf\|mapOf\|sequenceOf\|arrayOf)\s...` | pending #1032 conversion |
| ward:kotlin/use-require | ifExpression | `text=^if\s*\((?:[^()]\|\([^()]*\))*+\)\s*(?:\{\s*)?throw\s*IllegalArgumentException\s*\(\s*(?:"[^"]*"\s*)?\...` | pending #1032 conversion |
| ward:kotlin/use-require-not-null | postfixUnaryExpression | `text=\brequire\s*\(\s*[\w.]+\s*!=\s*null\s*\)` | pending #1032 conversion |
| ward:kotlin/useless-call-on-not-null | postfixUnaryExpression | `text=^(?:(?:"[^"]*"\|(?:listOf\|emptyList\|setOf\|mapOf\|mutableListOf\|mutableSetOf\|mutableMapOf\|sequenc...` | pending #1032 conversion |
| ward:kotlin/useless-postfix-expression | statement | `text=^(\w+)=\1(?:\+\+\|--)$` | pending #1032 conversion |
| ward:kotlin/wrong-equals-type-parameter | functionDeclaration | `text=funequals\s*\(\s*\w+\s*:\s*(?!Any\??\))[\w.?<>]+\s*\)` | pending #1032 conversion |

### python

| rule | node kinds | text regexes | plan |
|---|---|---|---|
| ward:python/abstract-base-class-without-abstract-method | classdef | `text=^class[^(]*\((?:[^()]*,)?(?:ABC\|abc\.ABC)(?:,[^()]*)?\):(?![\s\S]*abstractmethod)` | pending #1032 conversion |
| ward:python/ambiguous-class-name | classdef | `text=^class(l\|O\|I)(?!\w)` | pending #1032 conversion |
| ward:python/ambiguous-function-name | funcdef | `text=^def(l\|O\|I)\(` | pending #1032 conversion |
| ward:python/ambiguous-variable-name | expr_stmt | `text=^(l\|O\|I)\s*=(?!=)` | pending #1032 conversion |
| ward:python/assert-false | assert_stmt | `text=^assert(False)(?!\w)` | pending #1032 conversion |
| ward:python/assert-on-string-literal | assert_stmt | `text=^assert\s*[rRbBuUfF]{0,2}(?:'[^']*'\|"[^"]*")\s*(?:,.*)?$` | pending #1032 conversion |
| ward:python/assert-raises-exception | atom_expr | `text=\.assertRaises\(\s*(Exception\|BaseException)\s*\)` | pending #1032 conversion |
| ward:python/assert-tuple | assert_stmt | `text=^assert\s*\([^()]*,[^()]*\)\s*(,[\s\S]*)?$` | pending #1032 conversion |
| ward:python/assignment-to-os-environ | expr_stmt | `text=^os\.environ\s*=(?!=)` | pending #1032 conversion |
| ward:python/avoid-inline-conditionals | test | `text=if.*else` | pending #1032 conversion |
| ward:python/avoid-star-import | import_from | `text=\*$` | pending #1032 conversion |
| ward:python/bad-builtin | atom_expr | `text=^(?:map\|filter)\(` | pending #1032 conversion |
| ward:python/bad-classmethod-argument | decorated | `text=^(?:@[\w.]+(?:\([^)]*\))?\s*)*@classmethod\s*(?:async\s*)?def\w+\((?!cls[,)]\|\))` | pending #1032 conversion |
| ward:python/bad-dunder-name | funcdef | `text=^def__(?!(?:abs\|add\|aenter\|aexit\|aiter\|and\|anext\|await\|bool\|buffer\|bytes\|call\|ceil\|class_...` | pending #1032 conversion |
| ward:python/bad-exception-cause | raise_stmt | `text=from(\d+\|'[^']*'\|"[^"]*"\|True\|False)$` | pending #1032 conversion |
| ward:python/bad-format-string-key | expr | `text=^("[^"]*%\([^"]*"\|[\x27][^\x27]*%\([^\x27]*[\x27])%\{[\d(]` | pending #1032 conversion |
| ward:python/bad-open-mode | atom_expr | `text=^open\((?:[^,()]\|\([^()]*\))*,\s*(?:mode\s*=\s*)?['"](?![rwax](?:[bt]\+?\|\+[bt]?)?['"])[^'"]*['"]` | pending #1032 conversion |
| ward:python/bad-reversed-sequence | atom_expr | `text=^reversed\(\{.*\}\)$` | pending #1032 conversion |
| ward:python/bad-staticmethod-argument | decorated | `text=^@staticmethod\s*(?:async\s*)?def\s*\w+\s*\(\s*(?:self\|cls)\b` | pending #1032 conversion |
| ward:python/bad-str-strip-call | atom_expr | `text=^["'][^"']*["']\.(?:strip\|lstrip\|rstrip)\(["'][^"']*(.)[^"']*\1` | pending #1032 conversion |
| ward:python/bare-except | except_clause | `text=^except$` | pending #1032 conversion |
| ward:python/bit-count | atom_expr | `text=^bin\(.*\)\.count\(["']1["']\)$` | pending #1032 conversion |
| ward:python/broad-exception-raised | raise_stmt | `text=^raise(Exception\|BaseException)(\(\|$)` | pending #1032 conversion |
| ward:python/chained-comparison | and_test | `text=^(\w+)(<=?)(\w+)and\3(<=?)(\w+)$\|^(\w+)(>=?)(\w+)and\8(>=?)(\w+)$` | pending #1032 conversion |
| ward:python/chained-comparison-all-equal | and_test | `text=^(\w+)<=(\w+)and\2<=\1$\|^(\w+)>=(\w+)and\4>=\3$` | pending #1032 conversion |
| ward:python/comparison-of-constants | comparison | `text=^(\d+(\.\d+)?\|'[^']*'\|"[^"]*"\|True\|False\|None)(==\|!=\|<=\|>=\|<\|>)(\d+(\.\d+)?\|'[^']*'\|"[^"]*...` | pending #1032 conversion |
| ward:python/comparison-with-itself | comparison | `text=^([A-Za-z_][\w.]*)\s*(?:==\|!=\|<=\|>=\|<\|>)\s*\1$` | pending #1032 conversion |
| ward:python/condition-evals-to-constant | or_test,and_test | `text=^(?:(?:True\|False\|None\|\d+)(?:and\|or))+(?:True\|False\|None\|\d+)$` | pending #1032 conversion |
| ward:python/consider-math-not-float | atom_expr | `text=(?i)^float\(\s*[\x27\x22][+-]?(?:inf\|infinity\|nan)[\x27\x22]\s*\)` | pending #1032 conversion |
| ward:python/consider-merging-isinstance | or_test | `text=(?<!not)isinstance\((\w+),[^)]*\)orisinstance\(\1,` | pending #1032 conversion |
| ward:python/consider-refactoring-into-while-condition | while_stmt | `text=^while(?:True\|1):\s*if[^:]+:\s*break(?!\s*el(?:se\|if)\b)` | pending #1032 conversion |
| ward:python/consider-ternary-expression | if_stmt | `text=^if[^:]+:\s*(\w+)=[^=;]+?\s*else:\s*\1=[^=;]+?\s*$` | pending #1032 conversion |
| ward:python/consider-using-dict-items | for_stmt | `text=^for(\w+)in([\w.]+?)(?:\.keys\(\))?:.*\2\[\1\]` | pending #1032 conversion |
| ward:python/consider-using-enumerate | for_stmt | `text=^for(\w+)in(?:range\(len\((\w+)\)\)):.*\2\[\1\]` | pending #1032 conversion |
| ward:python/consider-using-f-string | atom_expr,expr>'%' | `text=^(?:'[^']*'\|"[^"]*")(?:\.format\(\|%(?!\{))` | pending #1032 conversion |
| ward:python/consider-using-from-import | import_name | `text=^import[\w.]*\.(\w+)as\1$` | pending #1032 conversion |
| ward:python/consider-using-get | if_stmt | `text=^if(\w+)in([\w.]+):\s*([\w.]+)=\2\[\1\]\s*(else:\s*\3=\S+)?\s*$` | pending #1032 conversion |
| ward:python/consider-using-in | or_test | `text=(\w+)==[\w.'"]+or\1==\|(\w+)!=[\w.'"]+and\2!=` | pending #1032 conversion |
| ward:python/consider-using-tuple | for_stmt,comp_for | `text=^for[\w,()*.]+in\[(?![^\]]*for\w+in)` | pending #1032 conversion |
| ward:python/debugger | atom_expr,import_name | `text=^(breakpoint\(\|(i\|pu)?pdb\.set_trace\()\|^import(pdb\|ipdb\|pudb)$` | pending #1032 conversion |
| ward:python/dict-get-with-none-default | atom_expr | `text=\.get\([^,()]+,None\)` | pending #1032 conversion |
| ward:python/dict-iter-missing-items | for_stmt | `text=^for(\w+),(\w+)in\{[^}]*\}(?!\.items\()` | pending #1032 conversion |
| ward:python/django-insecure-settings | expr_stmt | `text=^(?:DEBUG=True\|SECRET_KEY=["\x27][^"\x27]+["\x27]\|ALLOWED_HOSTS=\[["\x27]\*["\x27]\]\|(?:SESSION_COO...` | pending #1032 conversion |
| ward:python/dot-format-in-exception | raise_stmt | `text=^raise[\w.]+\(["'][^"']*["']\.format\(` | pending #1032 conversion |
| ward:python/duplicate-bases | classdef | `text=^class[^(]*\((?:[^,()]*,)*([\w.]+),(?:[^,()]*,)*\1[,)]` | pending #1032 conversion |
| ward:python/duplicate-handler-exception | except_clause | `text=^except\((?:[\w.]+,)*?([\w.]+),(?:[\w.]+,)*?\1[,)]` | pending #1032 conversion |
| ward:python/except-with-empty-tuple | except_clause | `text=^except\s*\(\s*\)` | pending #1032 conversion |
| ward:python/except-with-non-exception-classes | except_clause | `text=^except[\d"']` | pending #1032 conversion |
| ward:python/exec-builtin | atom_expr | `text=^exec\(` | pending #1032 conversion |
| ward:python/f-string-in-exception | raise_stmt | `text=^raise[\w.]+\(f["']` | pending #1032 conversion |
| ward:python/f-string-missing-placeholders | atom | `text=^[fF][rR]?(?:'[^'{]*'\|"[^"{]*")$` | pending #1032 conversion |
| ward:python/flask-debug-true | atom_expr | `text=\.run\(.*debug=True` | pending #1032 conversion |
| ward:python/flask-insecure-config | expr_stmt | `text=^\w+\.config\[["\x27](?:SESSION_COOKIE_SECURE\|SESSION_COOKIE_HTTPONLY\|REMEMBER_COOKIE_SECURE\|REMEMB...` | pending #1032 conversion |
| ward:python/format-string-without-interpolation | expr | `text=^("[^"%{]*"\|[\x27][^\x27%{]*[\x27])(%\|\.format\()` | pending #1032 conversion |
| ward:python/fromisoformat-replace-z | atom_expr | `text=fromisoformat\(.*\.replace\(["']Z["'],["']\+00:00["']\)\)$` | pending #1032 conversion |
| ward:python/function-call-in-default-argument | parameters | `text==\s*(?!tuple\(\|frozenset\()[A-Za-z_][\w.]*\(` | pending #1032 conversion |
| ward:python/future-feature-not-defined | import_from | `text=^from__future__import(?!(annotations\|generator_stop\|nested_scopes\|generators\|division\|absolute_im...` | pending #1032 conversion |
| ward:python/get-attr-with-constant | atom_expr | `text=^getattr\(\s*[^,()]+,\s*["'][A-Za-z_]\w*["']\s*\)` | pending #1032 conversion |
| ward:python/hardcoded-bind-all-interfaces | STRING | `text=^["']0\.0\.0\.0["']$` | pending #1032 conversion |
| ward:python/hardcoded-password-default | parameters | `text=(password\|passwd\|pwd\|secret\|token)\w*=(?!["'][^"']*(?i:\1)[^"']*["'])["'][^"']+["']` | pending #1032 conversion |
| ward:python/hardcoded-password-func-arg | argument | `text=^\w*(password\|passwd\|pwd\|secret\|token)\w*=["'][^"']+["']$` | pending #1032 conversion |
| ward:python/hardcoded-password-string | expr_stmt | `text=^\w*(password\|passwd\|pwd\|secret\|token)\w*=(?!=)(?!["'][^"']*(?i:\1)[^"']*["'])["'][^"']+["']$` | pending #1032 conversion |
| ward:python/hardcoded-temp-file | STRING | `text=^["']/tmp/` | pending #1032 conversion |
| ward:python/hashlib-digest-hex | atom_expr | `text=\.digest\(\)\.hex\(\)$` | pending #1032 conversion |
| ward:python/hex-literal-case | NUMBER,INTEGER | `text=^0[xX][0-9a-fA-F]*[a-f]` | pending #1032 conversion |
| ward:python/if-tuple | if_stmt | `text=^if\s*\(\s*[^()]*,[^()]*\)\s*:` | pending #1032 conversion |
| ward:python/illegal-catch | except_clause | `text=^except(Exception\|BaseException)(as\w+)?$` | pending #1032 conversion |
| ward:python/implicit-cwd | atom_expr | `text=^Path\(\)\.resolve\(\)$` | pending #1032 conversion |
| ward:python/in-dict-keys | comparison,for_stmt | `text=^for\w+in[\w.]+\.keys\(\):\|^(?!for\w+in[\w.]+\.keys\(\):)[^:]*in[\w.]+\.keys\(\)` | pending #1032 conversion |
| ward:python/invalid-all-format | expr_stmt | `text=^__all__=["']` | pending #1032 conversion |
| ward:python/invalid-all-object | expr_stmt | `text=^__all__\+?=[\[(].*?[\[(,](?:\d\|None\b\|True\b\|False\b)` | pending #1032 conversion |
| ward:python/invalid-class-object | expr_stmt | `text=^[\w.\[\]()]*\.__class__=(?:\d\|None\b\|True\b\|False\b\|\[\|\{\|['\"])` | pending #1032 conversion |
| ward:python/invalid-envvar-default | atom_expr | `text=^(?:os\.)?(?:getenv\|environ\.get)\((?:[^,()]\|\([^()]*\))*,\s*(?:-?\d\|True\b\|False\b\|\[\|\{\|\()` | pending #1032 conversion |
| ward:python/invalid-envvar-value | atom_expr | `text=^(?:os\.)?(?:getenv\|environ\.get)\((?:\d\|True\b\|False\b\|\[\|\{\|[^(),]*,(?:\d\|True\b\|False\b\|\[...` | pending #1032 conversion |
| ward:python/invalid-escape-sequence | atom | `text=^(?![rRbBfFuU]*[rR])[bBuUfF]{0,2}(?:'\|")(?:[^\\]\|\\[\s\S])*?\\[^\\'"abfnrtvx0-7NuU
]` | pending #1032 conversion |
| ward:python/invalid-match-args-definition | expr_stmt | `text=^__match_args__=(?!(?:\(\s*\)\|\((?:\s*(?:"[^"\\]*"\|\'[^\'\\]*\')\s*,)+(?:\s*(?:"[^"\\]*"\|\'[^\'\\]*...` | pending #1032 conversion |
| ward:python/invalid-print-syntax | expr_stmt | `text=^print>>` | pending #1032 conversion |
| ward:python/invalid-sequence-index | atom_expr | `text=^(?:\[[^\]\[]*\]\|"[^"]*"\|\'[^\']*\')\[(?:"\|\'\|None\b\|-?\d+\.\d+)` | pending #1032 conversion |
| ward:python/invalid-slice-index | atom_expr | `text=^(?:\[[^\]\[]*\]\|"[^"]*"\|\'[^\']*\')\[(?:(?:"\|\'\|\d+\.\d+)[^\]\[]*:\|[^\]\[]*:(?:"\|\'\|\d+\.\d+))` | pending #1032 conversion |
| ward:python/invalid-slice-step | atom_expr | `text=^(?:\[[^\]\[]*\]\|"[^"]*"\|\'[^\']*\'\|\([^)(]*\))\[[^\]\[]*::0\]` | pending #1032 conversion |
| ward:python/invalid-slots | expr_stmt | `text=^__slots__=(?:-?\d\|None\b\|True\b\|False\b)` | pending #1032 conversion |
| ward:python/invalid-slots-object | expr_stmt | `text=^__slots__=[\[(](?!(?:\s*(?:"[^"\\]+"\|\'[^\'\\]+\')\s*,)*\s*(?:(?:"[^"\\]+"\|\'[^\'\\]+\')\s*)?[\])]$)` | pending #1032 conversion |
| ward:python/invalid-star-assignment-target | expr_stmt | `text=^\*[\w.\[\]]+=(?!=)` | pending #1032 conversion |
| ward:python/invalid-unary-operand-type | expr_stmt | `text=(?:^\|=)[-+~](?:"\|\'\|None\b\|\[\|\{)` | pending #1032 conversion |
| ward:python/isinstance-second-argument-not-valid-type | atom_expr | `text=^isinstance\(\s*[\w.\[\]]+\s*,\s*(?:\d\|\"\|'\|None\b\|\[\|\{)` | pending #1032 conversion |
| ward:python/isinstance-type-none | atom_expr | `text=^isinstance\(.*,type\(None\)\)$` | pending #1032 conversion |
| ward:python/lambda-assignment | expr_stmt | `text=^[A-Za-z_]\w*=lambda` | pending #1032 conversion |
| ward:python/logging-f-string | atom_expr | `text=^(?:(?:\w+\.)*(?:logging\|log\|logger\|_logger\|LOGGER\|LOG)\|(?:\w+\.)*(?:logging\.)?getLogger\([^()]...` | pending #1032 conversion |
| ward:python/logging-percent-format | atom_expr | `text=^(?:(?:\w+\.)*(?:logging\|log\|logger\|_logger\|LOGGER\|LOG)\|(?:\w+\.)*(?:logging\.)?getLogger\([^()]...` | pending #1032 conversion |
| ward:python/logging-string-format | atom_expr | `text=^(?:(?:\w+\.)*(?:logging\|log\|logger\|_logger\|LOGGER\|LOG)\|(?:\w+\.)*(?:logging\.)?getLogger\([^()]...` | pending #1032 conversion |
| ward:python/magic-number | NUMBER | `text=^(?!(?:0\|1\|2)$)` | pending #1032 conversion |
| ward:python/match-class-bind-self | class_pattern | `text=^(?:bool\|bytearray\|bytes\|dict\|float\|frozenset\|int\|list\|set\|str\|tuple)\(\w+\)$` | pending #1032 conversion |
| ward:python/member-name | expr_stmt | `text=^self\.(?!_*[a-z][a-z0-9_]*=)\w+=` | pending #1032 conversion |
| ward:python/meta-class-abc-meta | classdef | `text=metaclass=ABCMeta\)` | pending #1032 conversion |
| ward:python/method-cache-max-size-none | decorated | `text=(?s)^(?:(?!def\b\|async\b)[\s\S])*?@(?:functools\.)?(?:lru_cache\((?:maxsize\s*=\s*)?None\)\|cache(?![...` | pending #1032 conversion |
| ward:python/misplaced-format-function | atom_expr | `text=^print\((?:[^()]\|\([^()]*\))*\)\.format\(` | pending #1032 conversion |
| ward:python/missing-javadoc-method | funcdef | `text=^def(?!_)\w+\((?:[^()]\|\([^()]*\))*\)(?:->[^:]*)?:(?![\s]*['"])` | pending #1032 conversion |
| ward:python/missing-javadoc-type | classdef | `text=^class(?!_)\w+(?:\((?:[^()]\|\([^()]*\))*\))?:(?![\s]*['"])` | pending #1032 conversion |
| ward:python/multi-value-repeated-key-literal | atom | `text=\{(?:[^{},]*,)*?("[^"]*"\|'[^']*'):(?:[^{},]*,)*?\1:` | pending #1032 conversion |
| ward:python/multi-value-repeated-key-variable | atom | `text=^\{(?:[^{},]*,)*?([A-Za-z_]\w*):(?:[^{},]*,)*?\1:` | pending #1032 conversion |
| ward:python/multiple-class-sub-patterns | class_pattern | `text=^\w+\((?:[^()]*,)?(\w+)=[^()]*,(?:[^()]*,)?\1=` | pending #1032 conversion |
| ward:python/multiple-imports-on-one-line | import_name | `text=,` | pending #1032 conversion |
| ward:python/multiple-starred-expressions | expr_stmt | `text=^\*[^=]*\*[^=]*=` | pending #1032 conversion |
| ward:python/mutable-argument-default | parameters | `text==\s*[\[{]` | pending #1032 conversion |
| ward:python/mutable-contextvar-default | atom_expr | `text=^(contextvars\.)?ContextVar\([\s\S]*default=[\[{]` | pending #1032 conversion |
| ward:python/nan-comparison | comparison | `text=(?:==\|!=\|<=\|>=\|<\|>)\s*(?:math\.nan\|np\.nan\|numpy\.nan\|float\(\s*['"][+-]?nan['"]\s*\))\|(?:mat...` | pending #1032 conversion |
| ward:python/nested-min-max | atom_expr | `text=^(min\|max)\((?:[^()]*,\s*)?\1\(` | pending #1032 conversion |
| ward:python/no-classmethod-decorator | expr_stmt | `text=^([A-Za-z_]\w*)\s*=\s*classmethod\(\1\)$` | pending #1032 conversion |
| ward:python/no-explicit-stacklevel | atom_expr | `text=^warnings\.warn\((?![\s\S]*stacklevel)` | pending #1032 conversion |
| ward:python/no-slots-in-namedtuple-subclass | classdef | `text=^class\w+\(namedtuple\((?!.*__slots__)` | pending #1032 conversion |
| ward:python/no-slots-in-str-subclass | classdef | `text=^class\w+\(str\)(?!.*__slots__)` | pending #1032 conversion |
| ward:python/no-slots-in-tuple-subclass | classdef | `text=^class\w+\(tuple\)(?!.*__slots__)` | pending #1032 conversion |
| ward:python/no-staticmethod-decorator | expr_stmt | `text=^([A-Za-z_]\w*)\s*=\s*staticmethod\(\1\)$` | pending #1032 conversion |
| ward:python/non-ascii-module-import | import_name,import_from | `text=[^\x00-\x7F]` | pending #1032 conversion |
| ward:python/non-ascii-name | name | `text=[^\x00-\x7F]` | pending #1032 conversion |
| ward:python/non-str-assignment-to-dunder-name | expr_stmt | `text=^[\w.\[\]()]*\.__name__=(?:\d\|None\b\|True\b\|False\b\|\[\|\{)` | pending #1032 conversion |
| ward:python/none-comparison | comparison | `text=(==\|!=)\s*None\b\|\bNone\s*(==\|!=)` | pending #1032 conversion |
| ward:python/not-a-mapping | atom_expr | `text=[(,]\*\*(?:\d\|"\|\'\|None\b\|True\b\|False\b\|\[)` | pending #1032 conversion |
| ward:python/not-an-iterable | for_stmt | `text=^for[^:]*?in(?:\d\|None\b\|True\b\|False\b)` | pending #1032 conversion |
| ward:python/not-callable | atom_expr | `text=^(?:\d[\d_.]*\|"[^"]*"\|\'[^\']*\'\|None\|True\|False)\(` | pending #1032 conversion |
| ward:python/numerical-prefixes-infixes-suffixes-character-case | NUMBER,INTEGER | `text=^(?:0X\|0O\|0B\|[0-9.]+E)` | pending #1032 conversion |
| ward:python/path-traversal | atom_expr | `text=^(?:open\|send_file\|Path\|os\.remove\|os\.listdir\|shutil\.\w+)\(.*\brequest\.(?:args\|GET\|POST\|for...` | pending #1032 conversion |
| ward:python/prefer-typing-namedtuple | atom_expr | `text=^(?:collections\.)?namedtuple\(\s*["'][^"']*["']\s*,\s*[\[("']` | pending #1032 conversion |
| ward:python/print-empty-string | atom_expr | `text=^print\((""\|'')(,end=(""\|''))?\)$` | pending #1032 conversion |
| ward:python/private-member-access | atom_expr | `text=^(?!self\.\|cls\.)\w+\._(?!_)(?!(?:replace\|asdict\|fields\|make\|field_defaults)\b)\w+` | pending #1032 conversion |
| ward:python/property-with-parameters | decorated | `text=^@property\s*(?:async\s*)?def\s*\w+\s*\(\s*\w+\s*,` | pending #1032 conversion |
| ward:python/raise-literal | raise_stmt | `text=^raise(["']\|\d)` | pending #1032 conversion |
| ward:python/raise-not-implemented | raise_stmt | `text=^raiseNotImplemented(\(\))?$` | pending #1032 conversion |
| ward:python/raising-format-tuple | raise_stmt | `text=^raise(?:builtins\.)?(?:Exception\|BaseException\|ValueError\|TypeError\|RuntimeError\|KeyError\|Index...` | pending #1032 conversion |
| ward:python/raw-string-in-exception | raise_stmt | `text=^raise[\w.]+\(["']` | pending #1032 conversion |
| ward:python/re-sub-positional-args | atom_expr | `text=^re\.(sub\|subn)\((?![\s\S]*\b(count\|flags)\s*=)(?:[^,()]+,){3}` | pending #1032 conversion |
| ward:python/redeclared-assigned-name | expr_stmt | `text=^(?:[A-Za-z_]\w*\s*,\s*)*((?!_(?!\w))[A-Za-z_]\w*)\s*,\s*(?:[A-Za-z_]\w*\s*,\s*)*\1\s*=(?!=)` | pending #1032 conversion |
| ward:python/redefined-builtin | expr_stmt,tfpdef | `text=^(?:abs\|aiter\|all\|anext\|any\|ascii\|bin\|bool\|breakpoint\|bytearray\|bytes\|callable\|chr\|classm...` | pending #1032 conversion |
| ward:python/redundant-log-base | atom_expr | `text=^(math\.)?log\(.+,(2\|10)\)$` | pending #1032 conversion |
| ward:python/redundant-tuple-in-exception-handler | except_clause | `text=^except\s*\(\s*[^,()]+,\s*\)` | pending #1032 conversion |
| ward:python/redundant-unittest-assert | atom_expr | `text=^self\.assert(?:True\|False)\(\s*(?:True\|False\|None\|-?\d[\d_.]*\|\x27[^\x27]*\x27\|\x22[^\x22]*\x22...` | pending #1032 conversion |
| ward:python/regex-flag-alias | atom_expr | `text=^re\.(A\|I\|L\|M\|S\|U\|X)$` | pending #1032 conversion |
| ward:python/request-without-timeout | atom_expr | `text=^requests\.(get\|post\|put\|delete\|patch\|head\|options\|request)\((?![^)]*timeout=)` | pending #1032 conversion |
| ward:python/server-side-request-forgery | atom_expr | `text=^(?:requests\.\w+\|urllib\.request\.urlopen\|urlopen\|httpx\.\w+)\((?:[^,()]*[+{(])?request\.(?:args\|...` | pending #1032 conversion |
| ward:python/set-attr-with-constant | atom_expr | `text=^setattr\(\s*[^,()]+,\s*["'][A-Za-z_]\w*["']\s*,` | pending #1032 conversion |
| ward:python/shallow-copy-environ | atom_expr | `text=^copy\.copy\(\s*os\.environ\s*\)` | pending #1032 conversion |
| ward:python/simplifiable-if-expression | test | `text=^(?:Trueif.+elseFalse\|Falseif.+elseTrue)$` | pending #1032 conversion |
| ward:python/simplify-boolean-return | if_stmt | `text=^if[^:]*:(?:\s*return(?:True\|False)\s*else:\s*return(?:True\|False)\|\s*(\w[\w.]*)\s*=\s*(?:True\|Fal...` | pending #1032 conversion |
| ward:python/single-string-used-for-slots | expr_stmt | `text=^__slots__=["']` | pending #1032 conversion |
| ward:python/six-py3 | atom_expr | `text=^six\.PY3(?!\w)` | pending #1032 conversion |
| ward:python/sorted-min-max | atom_expr | `text=^sorted\(.*\)\[(0\|-1)\]$` | pending #1032 conversion |
| ward:python/split-static-string | atom_expr | `text=^[\"'][^\"']*[\"']\.split\([\"'][^\"']*[\"']\)$` | pending #1032 conversion |
| ward:python/star-needs-assignment-target | expr_stmt | `text=^[^=]*=\*[\w.]+$` | pending #1032 conversion |
| ward:python/static-key-dict-comprehension | dictorsetmaker>comp_for | `text=^(?:"[^"]*"\|\x27[^\x27]*\x27\|\d[\w.]*\|True\|False\|None):` | pending #1032 conversion |
| ward:python/static-variable-name | expr_stmt | `text=^(?![a-z_][a-z0-9_]*=\|[A-Z_][A-Z0-9_]*=\|__\w*__=)[A-Za-z_]\w*=` | pending #1032 conversion |
| ward:python/subclass-builtin | classdef | `text=^class\w+\((dict\|list\|str)\)` | pending #1032 conversion |
| ward:python/subprocess-popen-preexec-fn | atom_expr | `text=(?s)^subprocess\.Popen\(.*\bpreexec_fn\s*=` | pending #1032 conversion |
| ward:python/subprocess-popen-with-shell-equals-true | atom_expr | `text=^subprocess\.(run\|call\|check_call\|check_output\|Popen)\(.*shell=True` | pending #1032 conversion |
| ward:python/subprocess-without-shell-equals-true | atom_expr | `text=^subprocess\.(run\|call\|check_call\|check_output\|Popen)\((?![^)]*shell=True)` | pending #1032 conversion |
| ward:python/super-with-arguments | atom_expr | `text=^super\(\s*\w+\s*,\s*(?:self\|cls)\s*\)` | pending #1032 conversion |
| ward:python/super-without-brackets | atom_expr | `text=^super\.\w; not-scope-text=(?<![\w.])super=(?!=)\|(?<![\w.])for(?:\w+,)*super(?:,\w+)*in\|(?<![\w.])as...` | pending #1032 conversion |
| ward:python/suspicious-eval-usage | atom_expr | `text=^eval\(` | pending #1032 conversion |
| ward:python/suspicious-insecure-hash-usage | atom_expr | `text=^(Crypto\|Cryptodome)\w*\.Hash\.(MD2\|MD4\|MD5\|SHA\|SHA1)\.new\(` | pending #1032 conversion |
| ward:python/suspicious-marshal-usage | atom_expr | `text=^marshal\.loads?\(` | pending #1032 conversion |
| ward:python/suspicious-non-cryptographic-random-usage | atom_expr | `scope-text=(?i)token\|secret\|passw\|nonce\|salt\|session\|otp\|key\|csrf\|auth\|crypt; text=^random\.(rand...` | pending #1032 conversion |
| ward:python/suspicious-pickle-usage | atom_expr | `text=^(pickle\|cPickle\|dill\|shelve)\.(load\|loads\|Unpickler)\(` | pending #1032 conversion |
| ward:python/sys-version-cmp-str10 | comparison | `text=sys\.version(<\|<=\|>\|>=\|==\|!=)["'][^"']["']` | pending #1032 conversion |
| ward:python/sys-version-cmp-str3 | comparison | `text=sys\.version(<\|<=\|>\|>=\|==\|!=)["'][^"']{2,}["']` | pending #1032 conversion |
| ward:python/sys-version-info-minor-cmp-int | comparison | `text=sys\.version_info\.minor(<\|<=\|>\|>=\|==\|!=)\d` | pending #1032 conversion |
| ward:python/sys-version-info0-eq3 | comparison | `text=sys\.version_info\[0\](==\|!=)3(?!\d)` | pending #1032 conversion |
| ward:python/sys-version-info1-cmp-int | comparison | `text=sys\.version_info\[1\](<\|<=\|>\|>=\|==\|!=)\d` | pending #1032 conversion |
| ward:python/sys-version-slice1 | atom_expr | `text=^sys\.version\[:1\]` | pending #1032 conversion |
| ward:python/sys-version-slice3 | atom_expr | `text=^sys\.version\[:3\]` | pending #1032 conversion |
| ward:python/sys-version0 | atom_expr | `text=^sys\.version\[0\]` | pending #1032 conversion |
| ward:python/sys-version2 | atom_expr | `text=^sys\.version\[2\]` | pending #1032 conversion |
| ward:python/template-autoescape-disabled | atom_expr | `text=^(?:\w+\.)*(?:Environment\|Template)\(.*\bautoescape=False\b.*\)$` | pending #1032 conversion |
| ward:python/too-many-star-expressions | expr_stmt | `text=^(?![\w.]+\()[^=]*\*[\w.]+[^=]*,[^=]*\*[\w.]+[^=]*=(?!=)` | pending #1032 conversion |
| ward:python/trailing-comma-tuple | expr_stmt | `text=^[^=]*=\s*[^=,()\[\]{}]+,\s*$` | pending #1032 conversion |
| ward:python/true-false-comparison | comparison | `text=(?:(?<=\s{4})(==\|!=)\s*(True\|False)\b\|(?<![\w\s])\s{0,3}(==\|!=)\s*(True\|False)\b\|(?<!\w)(?<![A-Z...` | pending #1032 conversion |
| ward:python/truncated-format-string | expr | `text=^(?:\x27\|\x22)[^\x27\x22]*(?<!%)(?:%%)*%(?:\x27\|\x22)\s*%` | pending #1032 conversion |
| ward:python/type-comparison | comparison | `text=\btype\s*\([^()]*\)\s*(==\|!=)\|(==\|!=)\s*type\s*\(` | pending #1032 conversion |
| ward:python/typevar-double-variance | expr_stmt | `text=TypeVar\(.*covariant=True.*contravariant=True\|TypeVar\(.*contravariant=True.*covariant=True` | pending #1032 conversion |
| ward:python/typevar-name-incorrect-variance | expr_stmt | `text=^(?:(?!\w+_co=)\w+=TypeVar\(.*covariant=True\|(?!\w+_contra=)\w+=TypeVar\(.*contravariant=True\|\w+_(?...` | pending #1032 conversion |
| ward:python/typevar-name-mismatch | expr_stmt | `text=^(\w+)=TypeVar\(['"](?!\1['"])` | pending #1032 conversion |
| ward:python/unary-prefix-increment-decrement | expr | `text=^(\+\+\|--)` | pending #1032 conversion |
| ward:python/unhashable-member | dictorsetmaker | `text=^(?:\[\|\{)` | pending #1032 conversion |
| ward:python/unintentional-type-annotation | expr_stmt | `text=^(?!self\.)[A-Za-z_]\w*(?:\.[A-Za-z_]\w*\|\[[^\]]*\])+:[^=]*$` | pending #1032 conversion |
| ward:python/unnecessary-call-around-sorted | atom_expr | `text=^(list\|reversed)\(\s*sorted\(` | pending #1032 conversion |
| ward:python/unnecessary-collection-call | atom_expr | `text=^(dict\|list\|tuple)\(\s*\)$\|^dict\(\s*\w+\s*=\|^dict\(\s*\*\*` | pending #1032 conversion |
| ward:python/unnecessary-comprehension | atom | `text=^(?:\[(\w+)for\1in(?![^\]]*if)[^\]]+\]\|\{(\w+)for\2in(?![^}]*if)[^}]+\}\|\{(\w+):(\w+)for\3,\4in(?![^...` | pending #1032 conversion |
| ward:python/unnecessary-comprehension-in-call | atom_expr | `text=^(any\|all\|sum\|max\|min\|list\|tuple)\(\[[^\]]*for[^\]]*\]\)$` | pending #1032 conversion |
| ward:python/unnecessary-dict-comprehension-for-iterable | atom | `text=^\{\w+:(None\|True\|False\|\d+)for\w+in[^}]+\}$` | pending #1032 conversion |
| ward:python/unnecessary-dict-index-lookup | for_stmt | `text=(?s)^for\s*([A-Za-z_]\w*)\s*,\s*[A-Za-z_]\w*\s*in\s*([A-Za-z_][\w.]*)\.items\(\)\s*:.*(?<![\w.])\2\[\1...` | pending #1032 conversion |
| ward:python/unnecessary-direct-lambda-call | atom_expr | `text=^\(\s*lambda[^)]*\)\s*\(` | pending #1032 conversion |
| ward:python/unnecessary-double-cast-or-process | atom_expr | `text=^(sorted\|list\|tuple\|set)\(\s*(list\|tuple\|set)\(` | pending #1032 conversion |
| ward:python/unnecessary-from-float | atom_expr | `text=^(Fraction\|Decimal)\.from_float\(\d+\.\d*\)$` | pending #1032 conversion |
| ward:python/unnecessary-generator-dict | atom_expr | `text=^dict\((?![\[{])[^\[\]]*?for[^\[\]]*?in[^\[\]]*\)$` | pending #1032 conversion |
| ward:python/unnecessary-generator-list | atom_expr | `text=^list\((?![\[{])[^\[\]]*?for[^\[\]]*?in[^\[\]]*\)$` | pending #1032 conversion |
| ward:python/unnecessary-generator-set | atom_expr | `text=^set\((?![\[{])[^\[\]]*?for[^\[\]]*?in[^\[\]]*\)$` | pending #1032 conversion |
| ward:python/unnecessary-list-call | atom_expr | `text=^list\(\[[^\]]*for[^\]]*\]\)$` | pending #1032 conversion |
| ward:python/unnecessary-list-comprehension-dict | atom_expr | `text=^dict\(\[[^\]]*for[^\]]*\]\)$` | pending #1032 conversion |
| ward:python/unnecessary-list-comprehension-set | atom_expr | `text=^set\(\[[^\]]*for[^\]]*\]\)$` | pending #1032 conversion |
| ward:python/unnecessary-list-index-lookup | for_stmt | `text=(?s)^for\s*([A-Za-z_]\w*)\s*,\s*[A-Za-z_]\w*\s*in\s*enumerate\(\s*([A-Za-z_][\w.]*)\s*\)\s*:.*(?<![\w....` | pending #1032 conversion |
| ward:python/unnecessary-literal-dict | atom_expr | `text=^dict\(\s*\[\s*\([^\]]*\)\s*(,\s*\([^\]]*\)\s*)*\]\s*\)$` | pending #1032 conversion |
| ward:python/unnecessary-literal-set | atom_expr | `text=^set\((?![^\])]*for)(\[[^\]]+\]\|\([^)]+\))\)$` | pending #1032 conversion |
| ward:python/unnecessary-literal-within-dict-call | atom_expr | `text=^dict\(\s*\{[^}]*\}\s*\)$` | pending #1032 conversion |
| ward:python/unnecessary-literal-within-list-call | atom_expr | `text=^list\((?![^\])]*for)(\[[^\]]*\]\|\([^)]*\))\)$` | pending #1032 conversion |
| ward:python/unnecessary-literal-within-tuple-call | atom_expr | `text=^tuple\((?![^\])]*for)(\[[^\]]*\]\|\([^)]*\))\)$` | pending #1032 conversion |
| ward:python/unnecessary-map | atom_expr | `text=^map\(lambda` | pending #1032 conversion |
| ward:python/unnecessary-negation | not_test | `text=^notnot\|^not[\w.()\[\]]+(?:==\|!=\|<=\|>=\|<\|>)` | pending #1032 conversion |
| ward:python/unnecessary-subscript-reversal | atom_expr | `text=^(reversed\|set\|sorted)\(\s*[\w.]+\[::-1\]\s*\)$` | pending #1032 conversion |
| ward:python/unpacking-non-sequence | expr_stmt | `text=^[^=:]*,[^=:]*=\s*(?:-?\d[\d_.]*\|None\|True\|False)\s*$` | pending #1032 conversion |
| ward:python/unreliable-callable-check | atom_expr | `text=^(hasattr\|getattr)\(\s*[^,()]+,\s*["']__call__["']` | pending #1032 conversion |
| ward:python/unsafe-yaml-load | atom_expr | `text=^yaml\.load\((?![^)]*SafeLoader)` | pending #1032 conversion |
| ward:python/unspecified-encoding | atom_expr | `text=^(?:(?:io\.)?open\(\|(?:pathlib\.)?Path\((?:[^()]\|\([^()]*\))*\)\.(?:read_text\|write_text\|open)\()(...` | pending #1032 conversion |
| ward:python/unsubscriptable-object | atom_expr | `text=^(?:None\|True\|False\|-?\d[\d_.]*)\s*\[` | pending #1032 conversion |
| ward:python/unsupported-assignment-operation | expr_stmt | `text=^(?:None\|True\|False\|-?\d[\d_.]*\|\x27[^\x27]*\x27\|\x22[^\x22]*\x22)\s*\[[^\]]*\]\s*=(?!=)` | pending #1032 conversion |
| ward:python/unsupported-delete-operation | del_stmt | `text=^del(?:None\|True\|False\|-?\d[\d_.]*\|\x27[^\x27]*\x27\|\x22[^\x22]*\x22)\[` | pending #1032 conversion |
| ward:python/unsupported-membership-test | comparison | `text=in(?:None\|True\|False\|-?\d[\d_.]*)$` | pending #1032 conversion |
| ward:python/use-implicit-booleaness-not-comparison | comparison | `text=(?:==\|!=)(?:\[\]\|\{\}\|\(\)\|''\|""\|list\(\)\|dict\(\)\|tuple\(\)\|set\(\)\|str\(\))\|^(?:\[\]\|\{\...` | pending #1032 conversion |
| ward:python/use-implicit-booleaness-not-len | if_stmt,while_stmt | `text=^(?:if\|while)(?:not)?len\((?:[^()]\|\([^()]*\))*\):` | pending #1032 conversion |
| ward:python/use-maxsplit-arg | atom_expr | `text=^(?![{\[(]).*?\.r?split\((?:'[^']*'\|"[^"]*"\|[^(),'"])*\)\[(?:0\|-1)\]` | pending #1032 conversion |
| ward:python/use-sequence-for-iteration | for_stmt,comp_for | `text=^for[^:]*?in\{[^:{}]+\}` | pending #1032 conversion |
| ward:python/useless-comparison | expr_stmt | `text=^(?![rRbBuUfF]{0,2}[\x22\x27])[^=()]*(==\|!=\|<=\|>=\|<\|>)[^=]*$` | pending #1032 conversion |
| ward:python/useless-contextlib-suppress | atom_expr | `text=^(contextlib\.)?suppress\(\s*\)` | pending #1032 conversion |
| ward:python/useless-expression | expr_stmt | `text=^(?![\s\S]*\b(?:yield\|await)\b)(?!\.\.\.\s*$)(?![rRbBuUfF]{0,2}(?:"""\|"\|\')[\s\S]*(?:"""\|"\|\')\s*...` | pending #1032 conversion |
| ward:python/useless-import-alias | dotted_as_name | `text=^([A-Za-z_]\w*)as\1$` | pending #1032 conversion |
| ward:python/useless-object-inheritance | classdef | `text=^class[A-Za-z_]\w*\(\s*object\s*\)\s*:` | pending #1032 conversion |
| ward:python/useless-with-lock | with_stmt | `text=^with(?:threading\.)?(?:Lock\|RLock\|Condition\|Semaphore\|BoundedSemaphore)\(\)` | pending #1032 conversion |
| ward:python/using-constant-test | if_stmt,test>'if' | `text=^if(?:None\|True\|False\|-?\d[\d_.]*\|\x27[^\x27]*\x27\|\x22[^\x22]*\x22):\|^(?!if(?![A-Za-z0-9_]))[\s...` | pending #1032 conversion |
| ward:python/weak-password-hash | atom_expr,expr_stmt | `text=^(?:hashlib\.(?:md5\|sha1\|sha224\|sha256\|sha384\|sha512)\|md5\|sha1)\(\w*(?:password\|passwd\|pwd)\w...` | pending #1032 conversion |
| ward:python/xml-external-entities | atom_expr | `text=^(?:\w+\.)*XMLParser\(.*\b(?:resolve_entities\|load_dtd)=True\b.*\)$\|^(?:\w+\.)*XMLParser\(.*\bno_net...` | pending #1032 conversion |
| ward:python/yoda-conditions | comparison | `text=^([\"'][^\"']*[\"']\|\d+)==` | pending #1032 conversion |
| ward:python/zip-dict-keys-and-values | atom_expr | `text=^zip\((\w+)\.keys\(\),\1\.values\(\)\)` | pending #1032 conversion |
| ward:python/zip-without-explicit-strict | atom_expr | `text=^zip\((?![\s\S]*\bstrict\s*=)` | pending #1032 conversion |

### swift

| rule | node kinds | text regexes | plan |
|---|---|---|---|
| ward:swift/array-init | postfix_expression | `text=\.map\{\$0\}$` | pending #1032 conversion |
| ward:swift/block-based-kvo | postfix_expression,function_declaration | `text=(^[\w.]*\.addObserver\(.*forKeyPath\|funcobserveValue\(forKeyPath)` | pending #1032 conversion |
| ward:swift/class-delegate-protocol | protocol_declaration | `text=^protocol\w*Delegate(?!:[^{]*(AnyObject\|class))(:[^{]*)?\{` | pending #1032 conversion |
| ward:swift/compiler-protocol-init | postfix_expression | `text=^[\w.]+\((arrayLiteral\|dictionaryLiteral\|stringLiteral\|integerLiteral\|floatLiteral\|booleanLiteral...` | pending #1032 conversion |
| ward:swift/computed-accessors-order | variable_declaration | `text=^[^{]*\{(?:nonmutating)?set[({]` | pending #1032 conversion |
| ward:swift/contains-over-filter-count | expression | `text=\.filter(\(where:[^)]*\)\|\{.*\})\.count(==\|!=\|>)0` | pending #1032 conversion |
| ward:swift/contains-over-filter-is-empty | expression | `text=\.filter(\(where:[^)]*\)\|\{.*\})\.isEmpty` | pending #1032 conversion |
| ward:swift/contains-over-first-not-nil | expression | `text=\.(first\|firstIndex)(\(where:[^)]*\)\|\{.*\})\)?(!=\|==)nil` | pending #1032 conversion |
| ward:swift/contains-over-range-nil-comparison | expression | `text=\.range\(of:[^)]*\)(!=\|==)nil` | pending #1032 conversion |
| ward:swift/control-statement | if_statement,while_statement,guard_statement,switch_statement | `text=^(?:(?:if\|while)\([^()]*+(?:\([^()]*\)[^()]*+)*+\)\{\|switch\([^(),]*+(?:\([^()]*\)[^(),]*+)*+\)\{\|g...` | pending #1032 conversion |
| ward:swift/discouraged-assert | postfix_expression | `text=^assert\(false[,)]` | pending #1032 conversion |
| ward:swift/discouraged-direct-init | postfix_expression | `text=^(UIDevice\|Bundle\|NSError)(\.init)?\(\)$` | pending #1032 conversion |
| ward:swift/discouraged-none-name | enum_case_name | `text=^none$` | pending #1032 conversion |
| ward:swift/discouraged-optional-boolean | type_ | `text=^Bool\?$` | pending #1032 conversion |
| ward:swift/discouraged-optional-collection | type_ | `text=^(\[[^\]]*\]\|Array<[^>]*>\|Dictionary<[^>]*>\|Set<[^>]*>)\?$` | pending #1032 conversion |
| ward:swift/dynamic-inline | function_declaration,variable_declaration | `text=^(?=.*@inline\(__always\))(?=.*dynamic)` | pending #1032 conversion |
| ward:swift/empty-catch-block | catch_clause | `text=\{\}$` | pending #1032 conversion |
| ward:swift/empty-collection-literal | binary_expression | `text=^(==\|!=)(\[\]\|\[:\])$` | pending #1032 conversion |
| ward:swift/empty-enum-arguments | enum_case_pattern | `text=\((?:let\|var)?_\)$` | pending #1032 conversion |
| ward:swift/empty-parameters | function_type | `text=^\(Void\)->` | pending #1032 conversion |
| ward:swift/empty-string | binary_expression | `text=^(==\|!=)""$` | pending #1032 conversion |
| ward:swift/empty-xctest-method | function_declaration | `text=^functest\w*\(\)\{\}$` | pending #1032 conversion |
| ward:swift/explicit-top-level-acl | class_declaration,struct_declaration,enum_declaration,protocol_declaration,function_declaration,variable_declaration,constant_declaration,typealias_declaration | `text=^(?!(@\w+\|static\|final\|class\|dynamic\|override\|lazy\|weak\|unowned\|required\|convenience\|mutati...` | pending #1032 conversion |
| ward:swift/explicit-type-interface | pattern_initializer | `text=^(?!_=)\w+=` | pending #1032 conversion |
| ward:swift/fatal-error-message | postfix_expression | `text=^fatalError\(\)$` | pending #1032 conversion |
| ward:swift/first-where | expression | `text=\.filter(\(where:[^)]*\)\|\{[^}]*\})\.first(?![A-Za-z_(])` | pending #1032 conversion |
| ward:swift/flatmap-over-map-reduce | expression | `text=\.map(\{.*\}\|\([^)]*\))\.reduce\(\[\],\+\)` | pending #1032 conversion |
| ward:swift/ibinspectable-in-extension | variable_declaration | `text=^@IBInspectable` | pending #1032 conversion |
| ward:swift/identical-operands | expression | `text=^([\w.]+)(==\|!=\|<=\|>=\|<\|>\|&&\|\\|\\|)\1$` | pending #1032 conversion |
| ward:swift/implicit-getter | variable_declaration | `text=^[^{]*\{get\{(?!.*\}(?:nonmutating\|mutating)?set[({]).*\}\}$` | pending #1032 conversion |
| ward:swift/implicit-optional-initialization | variable_declaration | `text=\?=nil$` | pending #1032 conversion |
| ward:swift/is-disjoint | expression | `text=\.intersection\([^)]*\)\.isEmpty` | pending #1032 conversion |
| ward:swift/joined-default-parameter | expression | `text=\.joined\(separator:""\)` | pending #1032 conversion |
| ward:swift/large-tuple | tuple_type | `text=^\([^(),]+,[^(),]+,[^(),]+` | pending #1032 conversion |
| ward:swift/last-where | expression | `text=\.filter(\(where:[^)]*\)\|\{[^}]*\})\.last(?![A-Za-z_(])` | pending #1032 conversion |
| ward:swift/legacy-cggeometry-functions | postfix_expression | `text=^CGRect(Contains(Point\|Rect)\|Get(Height\|Max[XY]\|Mid[XY]\|Min[XY]\|Width)\|Inset\|Integral\|Interse...` | pending #1032 conversion |
| ward:swift/legacy-constant | declaration_identifier | `text=^M_PI$` | pending #1032 conversion |
| ward:swift/legacy-constructor | postfix_expression | `text=^(CG(Point\|Rect\|Size\|Vector)Make\|NSEdgeInsetsMake\|NSMake(Point\|Range\|Rect\|Size)\|UIEdgeInsetsM...` | pending #1032 conversion |
| ward:swift/legacy-hashing | variable_declaration | `text=varhashValue(?![A-Za-z0-9_])` | pending #1032 conversion |
| ward:swift/legacy-multiple | expression | `text=%\w+(==\|!=)0(?!\w)` | pending #1032 conversion |
| ward:swift/legacy-nsgeometry-functions | postfix_expression | `text=^NS(ContainsRect\|EdgeInsetsEqual\|EqualPoints\|EqualRects\|EqualSizes\|Height\|InsetRect\|IntegralRec...` | pending #1032 conversion |
| ward:swift/legacy-random | postfix_expression | `text=^(arc4random\|arc4random_uniform\|drand48)\(` | pending #1032 conversion |
| ward:swift/legacy-swiftui-aspect-ratio | postfix_expression | `text=aspectRatio\(contentMode:(ContentMode)?\.(fit\|fill)\)` | pending #1032 conversion |
| ward:swift/legacy-uigraphics-function | postfix_expression | `text=^UIGraphics(BeginImageContext(WithOptions)?\|EndImageContext\|GetImageFromCurrentImageContext)\(` | pending #1032 conversion |
| ward:swift/modifier-order | declaration_modifiers,class_declaration,struct_declaration,enum_declaration,protocol_declaration | `text=^(static\|class\|final\|override\|required\|convenience\|dynamic\|lazy\|mutating\|nonmutating\|weak\|u...` | pending #1032 conversion |
| ward:swift/multiple-closures-with-trailing-closure | postfix_expression | `text=\(\w+:\{[^{}]*\}\)\{` | pending #1032 conversion |
| ward:swift/nimble-operator | postfix_expression | `text=^expect\(.*\)\.(to\|toNot\|notTo)\(equal\(` | pending #1032 conversion |
| ward:swift/no-extension-access-modifier | extension_declaration | `text=^(?:@\w+)*(?:private\|fileprivate\|internal\|public\|open)extension` | pending #1032 conversion |
| ward:swift/no-fallthrough-only | switch_case | `text=^(case[^:]*\|default):fallthrough$` | pending #1032 conversion |
| ward:swift/non-optional-string-data-conversion | postfix_expression | `text=^"[^"]*"\.data\(using:\.utf8\)$` | pending #1032 conversion |
| ward:swift/notification-center-detachment | postfix_expression | `text=\.removeObserver\(self(?:\)\|,\s*name:)` | pending #1032 conversion |
| ward:swift/ns-number-init-as-function-reference | postfix_expression | `text=^(NSNumber\|NSDecimalNumber)\.init$` | pending #1032 conversion |
| ward:swift/nslocalizedstring-key | postfix_expression | `text=^NSLocalizedString\((?!")` | pending #1032 conversion |
| ward:swift/nslocalizedstring-require-bundle | postfix_expression | `text=^NSLocalizedString\((?!.*bundle:)` | pending #1032 conversion |
| ward:swift/optional-data-string-conversion | postfix_expression | `text=^String(\.init)?\(decoding:.*,as:UTF8\.self\)$` | pending #1032 conversion |
| ward:swift/override-in-extension | function_declaration,variable_declaration,subscript_declaration | `text=^(?:@\w+\|private\|fileprivate\|internal\|public\|open\|final\|static\|class\|dynamic\|required\|conve...` | pending #1032 conversion |
| ward:swift/pattern-matching-keywords | enum_case_pattern | `text=\((let\|var)\w+,(let\|var)\w+` | pending #1032 conversion |
| ward:swift/prefer-asset-symbols | postfix_expression | `text=^(UIImage\|NSImage\|UIColor\|NSColor\|Color)\(named:` | pending #1032 conversion |
| ward:swift/prefer-nimble | postfix_expression | `text=^XCTAssert\w*\(` | pending #1032 conversion |
| ward:swift/prefer-type-checking | expression | `text=as\?[\w.<>\[\]?]*\)?!=nil` | pending #1032 conversion |
| ward:swift/prefer-zero-over-explicit-init | postfix_expression | `text=^(CGPoint\(x:0,y:0\)\|CGSize\(width:0,height:0\)\|CGRect\(x:0,y:0,width:0,height:0\)\|CGVector\(dx:0,d...` | pending #1032 conversion |
| ward:swift/private-action | function_declaration | `text=^@IBAction(?!private\|fileprivate)` | pending #1032 conversion |
| ward:swift/private-over-fileprivate | class_declaration,struct_declaration,enum_declaration,actor_declaration,protocol_declaration,function_declaration,constant_declaration,variable_declaration,typealias_declaration | `text=^fileprivate(?!\(set\))` | pending #1032 conversion |
| ward:swift/private-subject | variable_declaration | `text=^(?!(@\w+)*(private\|fileprivate))(@\w+)*(var\|let)\w+[:=](PassthroughSubject\|CurrentValueSubject)` | pending #1032 conversion |
| ward:swift/private-swiftui-state | variable_declaration | `text=^@State(?:Object)?+(?!private\|fileprivate)` | pending #1032 conversion |
| ward:swift/private-unit-test | function_declaration | `text=^(@\w+)*(private\|fileprivate)functest\w*\(\)(async)?(throws)?\{` | pending #1032 conversion |
| ward:swift/protocol-property-accessors-order | protocol_property_declaration | `text=\{setget\}` | pending #1032 conversion |
| ward:swift/quick-discouraged-focused-test | postfix_expression | `text=^f(it\|describe\|context)\(.*\{.*\}$` | pending #1032 conversion |
| ward:swift/quick-discouraged-pending-test | postfix_expression | `text=^x(it\|describe\|context)\(.*\{.*\}$` | pending #1032 conversion |
| ward:swift/reduce-boolean | expression | `text=\.reduce\((true\|false)[,)]` | pending #1032 conversion |
| ward:swift/reduce-into | expression | `text=\.reduce\(("[^"]*"\|\[\]\|\[:\]\|(Array\|Set\|Dictionary)<[^>]*>\(\))[,)]` | pending #1032 conversion |
| ward:swift/redundant-discardable-let | constant_declaration | `text=^let_=` | pending #1032 conversion |
| ward:swift/redundant-nil-coalescing | binary_expression | `text=^\?\?nil$` | pending #1032 conversion |
| ward:swift/redundant-objc-attribute | function_declaration,variable_declaration | `text=^@objc(\(\w+\))?@IB(Action\|Outlet\|Inspectable\|Designable)` | pending #1032 conversion |
| ward:swift/redundant-set-access-control | variable_declaration | `text=^(private\|fileprivate\|internal\|public)\1\(set\)` | pending #1032 conversion |
| ward:swift/redundant-string-enum-value | raw_value_style_enum_case | `text=^([A-Za-z_]\w*)="\1"$` | pending #1032 conversion |
| ward:swift/self-in-property-initialization | variable_declaration | `text=^(?!.*lazy)[^{]*=(?:(?!\{\s*(?:didSet\|willSet)\b).)*self\.` | pending #1032 conversion |
| ward:swift/shorthand-operator | expression | `text=^(\w+)=\1[-+*/]\w` | pending #1032 conversion |
| ward:swift/shorthand-optional-binding | optional_binding_condition | `text=^(let\|var)(\w+)=\2$` | pending #1032 conversion |
| ward:swift/sorted-first-last | expression | `text=\.sorted(\(by:[^)]*\)\|\{.*\}\|\(\))?\.(first\|last)(?![A-Za-z_(])` | pending #1032 conversion |
| ward:swift/static-operator | function_declaration | `text=^(?:@\w+(?:\([^)]*\))?\|[a-z]+(?:\([^)]*\))?)*func[/=\-+!*%<>&\|^~?.]` | pending #1032 conversion |
| ward:swift/strict-fileprivate | access_level_modifier | `text=^fileprivate(\s*\(\s*set\s*\))?$` | pending #1032 conversion |
| ward:swift/strong-iboutlet | variable_declaration | `text=^@IBOutlet(private\|fileprivate)?weak` | pending #1032 conversion |
| ward:swift/syntactic-sugar | type_identifier | `text=^(Array\|Dictionary\|Optional)<` | pending #1032 conversion |
| ward:swift/toggle-bool | expression | `text=^([\w.]+)=!\1$` | pending #1032 conversion |
| ward:swift/unavailable-condition | if_statement | `text=^if#(available\|unavailable)\([^)]*\)\{\}` | pending #1032 conversion |
| ward:swift/unavailable-function | function_declaration | `text=^(?!.*unavailable)func.*\{fatalError\([^)]*\)\}$` | pending #1032 conversion |
| ward:swift/unneeded-break-in-switch | switch_case | `text=^(case[^:]*\|default):.+(?<![A-Za-z0-9_])break$` | pending #1032 conversion |
| ward:swift/unneeded-throws-rethrows | function_declaration | `not-ancestor-text=^(?:(?!\bwhere\b)[^{<:]\|<[^>]*>)*:; text=^(?:@(?:(?!func)\w)++(?:\((?:[^()]\|\([^()]*\))...` | pending #1032 conversion |
| ward:swift/untyped-error-in-catch | catch_clause | `text=^catch(let\|var)(?!\w+as)\w+\{` | pending #1032 conversion |
| ward:swift/unused-control-flow-label | labeled_statement | `text=^(\w+):(?!.*(break\|continue)\1(?![A-Za-z0-9_]))` | pending #1032 conversion |
| ward:swift/unused-enumerated | for_in_statement | `text=^for\((_,\w+\|\w+,_)\)in.*\.enumerated\(\)` | pending #1032 conversion |
| ward:swift/unused-optional-binding | optional_binding_condition | `text=^(?:let\|var)_=` | pending #1032 conversion |
| ward:swift/void-return | function_result | `text=^->\(\)$` | pending #1032 conversion |
| ward:swift/weak-delegate | variable_declaration | `text=^(?!.*weak)[a-z]*var\w*[dD]elegate:(?![^={]*\{\s*(?!didSet\|willSet))` | pending #1032 conversion |
| ward:swift/xctfail-message | postfix_expression | `text=^XCTFail\(\)$` | pending #1032 conversion |

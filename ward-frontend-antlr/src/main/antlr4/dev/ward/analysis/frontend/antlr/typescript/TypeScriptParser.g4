/*
 * The MIT License (MIT)
 *
 * Copyright (c) 2014 by Bart Kiers (original author) and Alexandre Vitorelli (contributor -> ported to CSharp)
 * Copyright (c) 2017 by Ivan Kochurkin (Positive Technologies):
    added ECMAScript 6 support, cleared and transformed to the universal grammar.
 * Copyright (c) 2018 by Juan Alvarez (contributor -> ported to Go)
 * Copyright (c) 2019 by Andrii Artiushok (contributor -> added TypeScript support)
 * Copyright (c) 2024 by Andrew Leppard (www.wegrok.review)
 *
 * Permission is hereby granted, free of charge, to any person
 * obtaining a copy of this software and associated documentation
 * files (the "Software"), to deal in the Software without
 * restriction, including without limitation the rights to use,
 * copy, modify, merge, publish, distribute, sublicense, and/or sell
 * copies of the Software, and to permit persons to whom the
 * Software is furnished to do so, subject to the following
 * conditions:
 *
 * The above copyright notice and this permission notice shall be
 * included in all copies or substantial portions of the Software.
 *
 * THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND,
 * EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES
 * OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND
 * NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT
 * HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY,
 * WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING
 * FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR
 * OTHER DEALINGS IN THE SOFTWARE.
 */

// $antlr-format alignTrailingComments true, columnLimit 150, minEmptyLines 1, maxEmptyLinesToKeep 1, reflowComments false, useTab false
// $antlr-format allowShortRulesOnASingleLine false, allowShortBlocksOnASingleLine true, alignSemicolons hanging, alignColons hanging

parser grammar TypeScriptParser;

options {
    tokenVocab = TypeScriptLexer;
    superClass = TypeScriptParserBase;
}

// SupportSyntax

initializer
    : '=' singleExpression
    ;

bindingPattern
    : (arrayLiteral | objectLiteral)
    ;

// TypeScript SPart
// A.1 Types
typeParameters
    : '<' typeParameterList? '>'
    ;

typeParameterList
    : typeParameter (',' typeParameter)* ','?
    ;

typeParameter
    : typeParameterModifier* identifier constraint? ('=' typeArgument)?
    | typeParameters
    ;
typeParameterModifier
    : constModifier
    | varianceModifier
    ;
constModifier
    : Const
    ;
// `in` and `out` variance annotations; `out` is not a reserved word
varianceModifier
    : In
    | Out
    ;
constraint
    : 'extends' type_
    ;

typeArguments
    : '<' typeArgumentList? '>'
    ;

typeArgumentList
    : typeArgument (',' typeArgument)*
    ;

typeArgument
    : type_
    ;

// Union and intersection types can have a leading '|' or '&'
// See https://github.com/microsoft/TypeScript/pull/12386
type_
    : conditionalType
    | ('|' | '&')? unionOrIntersectionOrPrimaryType
    | functionType
    | constructorType
    | typeGeneric
    ;
conditionalType
    : unionOrIntersectionOrPrimaryType 'extends' (unionOrIntersectionOrPrimaryType | functionType | constructorType) '?' type_ ':' type_
    ;
unionOrIntersectionOrPrimaryType
    : unionOrIntersectionOrPrimaryType '|' unionOrIntersectionOrPrimaryType # Union
    | unionOrIntersectionOrPrimaryType '&' unionOrIntersectionOrPrimaryType # Intersection
    | primaryType                                                           # Primary
    ;

primaryType
    : '(' type_ ')'                              # ParenthesizedPrimType
    | readonlyType                               # ReadonlyPrimType
    | importType                                 # ImportPrimType
    | templateStringType                         # TemplateStringPrimType
    | inferType                                  # InferPrimType
    | predefinedType                             # PredefinedPrimType
    // Predicates before the reference: in a member signature the reference alone can also be followed by
    // an empty `eos`, so `m(): x is T` is ambiguous and the earlier alternative must be the predicate
    // A predicate's type may start with a leading '|' or '&', like any union or intersection
    | Asserts (This | typeReference) (Is ('|' | '&')? primaryType)? # AssertsPrimType
    | (typeReference | This | Module) Is ('|' | '&')? primaryType # RedefinitionOfType
    // Before the reference: `keyof` is also a name, and `x as keyof T` would end at `keyof`
    | KeyOf primaryType                          # KeyOfType
    | typeReference                              # ReferencePrimType
    | mappedType                                 # MappedPrimType
    | objectType                                 # ObjectPrimType
    | primaryType {this.notLineTerminator()}? '[' primaryType? ']' # ArrayPrimType
    | '[' tupleElementTypes? ']'                 # TuplePrimType
    | typeQuery                                  # QueryPrimType
    | This                                       # ThisPrimType
    | ReadOnly primaryType                       # ReadonlyPrimType
    ;

predefinedType
    : Any
    | NullLiteral
    | Number
    | DecimalLiteral
    | BigDecimalIntegerLiteral
    | '-' DecimalLiteral
    | '-' BigDecimalIntegerLiteral
    | Boolean
    | BooleanLiteral
    | String
    | StringLiteral
    | Unique? Symbol
    | Never
    | Undefined
    | Object
    | Void
    ;

readonlyType
    : ReadOnly primaryType
    ;
templateStringType
    : BackTick templateStringTypeAtom* BackTick
    ;
templateStringTypeAtom
    : TemplateStringAtom
    | TemplateStringEscapeAtom
    | TemplateStringStartExpression type_ TemplateCloseBrace
    ;
inferType
    : Infer identifier constraint?
    ;
typeReference
    : typeName typeGeneric?
    ;
typeGeneric
    : '<' typeArgumentList typeGeneric?'>'
    ;

typeName
    : {this.notQualifiedNameAhead()}? identifier
    | namespaceName
    ;

objectType
    : '{' typeBody? '}'
    ;

// `{ readonly [K in keyof T as U]?: T[K] }`: before the object type, whose computed property name
// would read `K in Keys` as an expression
mappedType
    : '{' mappedTypeModifier? '[' identifier In type_ (As type_)? ']' mappedTypeOptional? typeAnnotation? (SemiColon | ',')? '}'
    ;
mappedTypeModifier
    : ('+' | '-')? ReadOnly
    ;
mappedTypeOptional
    : ('+' | '-')? '?'
    ;

typeBody
    : typeMemberList (SemiColon | ',')?
    ;

typeMemberList
    : typeMember ((SemiColon | ',' | {this.lineTerminatorAhead()}?) typeMember)*
    ;

// The property comes last: members may end at a line break, so `run` followed by `(): void` on the
// next line could be read as two members, and the earlier alternative wins when both parse.
typeMember
    : callSignature
    | constructSignature
    | indexSignature
    | getter '(' ')' typeAnnotation?
    | setter '(' parameterList? ')'
    | methodSignature ('=>' type_)?
    | propertySignatur
    ;

arrayType
    : primaryType {this.notLineTerminator()}? '[' ']'
    ;

tupleType
    : '[' tupleElementTypes? ']'
    ;

// Tuples can have a trailing comma. See https://github.com/Microsoft/TypeScript/issues/28893
tupleElementTypes
    : tupleElementType (',' tupleElementType)* ','?
    ;
tupleElementType
    : Ellipsis? (identifier '?'? ':')? type_ '?'?
    ;
functionType
    : typeParameters? '(' parameterList? ')' '=>' type_
    ;

constructorType
    : 'new' typeParameters? '(' parameterList? ')' '=>' type_
    ;

typeQuery
    : 'typeof' (importType | typeQueryExpression)
    ;

// `import('module').Name<Args>`
importType
    : Import '(' StringLiteral ')' ('.' identifierName)* typeGeneric?
    ;

typeQueryExpression
    : identifier
    | (identifierName '.')+ identifierName
    ;

propertySignatur
    : ReadOnly? propertyName '?'? typeAnnotation? ('=>' type_)?
    ;

typeAnnotation
    : ':' type_
    ;

callSignature
    : typeParameters? '(' parameterList? ')' typeAnnotation?
    ;

// Function parameter list can have a trailing comma.
// See https://github.com/Microsoft/TypeScript/issues/16152
parameterList
    : restParameter
    | parameter (',' parameter)* (',' restParameter)? ','?
    ;

requiredParameterList
    : requiredParameter (',' requiredParameter)*
    ;

parameter
    : requiredParameter
    | optionalParameter
    ;

optionalParameter
    : decoratorList? (
        accessibilityModifier? identifierOrPattern (
            '?' typeAnnotation?
            | typeAnnotation? initializer
        )
    )
    ;

restParameter
    : '...' singleExpression typeAnnotation?
    ;

requiredParameter
    : decoratorList? accessibilityModifier? identifierOrPattern typeAnnotation?
    ;

accessibilityModifier
    : Public
    | Private
    | Protected
    ;

identifierOrPattern
    : identifierName
    | bindingPattern
    ;

constructSignature
    : 'new' typeParameters? '(' parameterList? ')' typeAnnotation?
    ;

indexSignature
    : ReadOnly? '[' identifier ':' type_ ']' typeAnnotation
    ;

methodSignature
    : propertyName '?'? callSignature
    ;

typeAliasDeclaration
    : Export? Declare? 'type' identifier typeParameters? '=' type_ eos
    ;

constructorDeclaration
    : accessibilityModifier? Constructor '(' formalParameterList? ')' (
        ('{' functionBody '}')
        | SemiColon
    )?
    ;

// A.5 Interface

interfaceDeclaration
    : Export? Declare? Interface identifier typeParameters? interfaceExtendsClause? objectType SemiColon?
    ;

interfaceExtendsClause
    : Extends classOrInterfaceTypeList
    ;

classOrInterfaceTypeList
    : typeReference (',' typeReference)*
    ;

// A.7 Interface

enumDeclaration
    : Declare? Const? Enum identifier '{' enumBody? '}'
    ;

enumBody
    : enumMemberList ','?
    ;

enumMemberList
    : enumMember (',' enumMember)*
    ;

enumMember
    : propertyName ('=' singleExpression)?
    ;

// A.8 Namespaces

namespaceDeclaration
    : Declare? (Namespace namespaceName | Module (StringLiteral | namespaceName) | Global) '{' statementList? '}'
    ;

namespaceName
    : identifier ('.'+ identifier)*
    ;

importAliasDeclaration
    : identifier '=' namespaceName SemiColon
    ;

// Ext.2 Additions to 1.8: Decorators

decoratorList
    : decorator+
    ;

decorator
    : '@' (decoratorMemberExpression | decoratorCallExpression)
    ;

decoratorMemberExpression
    : identifier
    | decoratorMemberExpression '.' identifierName
    | '(' singleExpression ')'
    ;

decoratorCallExpression
    : decoratorMemberExpression typeArguments? arguments
    ;

// ECMAPart
program
    : HashBangLine? sourceElements? EOF
    ;

sourceElement
    : ({this.notExportClauseAhead()}? Export)? statement
    ;

statement
    : block
    | usingDeclaration
    | typeAliasDeclaration
    | namespaceDeclaration //ADDED
    | classDeclaration
    | variableStatement
    | importStatement
    | importEqualsDeclaration
    | exportStatement
    | emptyStatement_
    | abstractDeclaration //ADDED
    | functionDeclaration
    | interfaceDeclaration //ADDED
    | ifStatement
    | iterationStatement
    | continueStatement
    | breakStatement
    | returnStatement
    | yieldStatement
    | withStatement
    | labelledStatement
    | switchStatement
    | throwStatement
    | tryStatement
    | debuggerStatement
    | arrowFunctionDeclaration
    | generatorFunctionDeclaration
    | enumDeclaration      //ADDED
    | Export statement
    | expressionStatement
    ;

block
    : '{' statementList? '}'
    ;

statementList
    : statement+
    ;

abstractDeclaration
    : Abstract (identifier callSignature | variableStatement) eos
    ;

importStatement
    : Import importFromBlock
    ;

importFromBlock
    : typeOnlyModifier? importDefault? (importNamespace | importModuleItems) importFrom importAttributes? eos
    | StringLiteral importAttributes? eos
    ;
importModuleItems
    : '{' (importAliasName ',')* (importAliasName ','?)? '}'
    ;
importAliasName
    : typeOnlyModifier? moduleExportName (As importedBinding)?
    ;
// `import type` and `export type`, and the `type` marker on one specifier
typeOnlyModifier
    : TypeAlias
    ;
importAttributes
    : With '{' (importAttribute (',' importAttribute)* ','?)? '}'
    ;
importAttribute
    : moduleExportName ':' StringLiteral
    ;
moduleExportName
    : identifierName
    | StringLiteral
    ;

// yield and await are permitted as BindingIdentifier in the grammar
importedBinding
    : Identifier
    | Yield
    | Await
    ;

importDefault
    : aliasName ','
    ;

importNamespace
    : ('*' | identifierName) (As identifierName)?
    ;

importFrom
    : From StringLiteral
    ;

aliasName
    : identifierName (As identifierName)?
    ;

exportStatement
    : Export Default interfaceDeclaration                # ExportDefaultInterface
    | Export typeOnlyModifier? Default? (exportFromBlock | declaration) eos # ExportDeclaration
    | Export Default singleExpression eos                 # ExportDefaultDeclaration
    | Export '=' singleExpression eos                      # ExportAssignment
    ;

exportFromBlock
    : importNamespace importFrom importAttributes? eos
    | exportModuleItems (importFrom importAttributes?)? eos
    ;
exportModuleItems
    : '{' (exportAliasName ',')* (exportAliasName ','?)? '}'
    ;
exportAliasName
    : typeOnlyModifier? moduleExportName (As moduleExportName)?
    ;

declaration
    : variableStatement
    | classDeclaration
    | functionDeclaration
    ;

// `using` and `await using` declarations; `using` is not a reserved word
usingDeclaration
    : Await? Using variableDeclarationList eos
    ;
variableStatement
    : bindingPattern typeAnnotation? initializer SemiColon?
    | accessibilityModifier? varModifier ReadOnly? variableDeclarationList SemiColon?
    | Declare varModifier? variableDeclarationList SemiColon?
    ;

variableDeclarationList
    : variableDeclaration (',' variableDeclaration)*
    ;

variableDeclaration
    : (identifierOrKeyWord | arrayLiteral | objectLiteral) '!'? typeAnnotation? (
        '=' typeParameters? singleExpression
    )? // ECMAScript 6: Array & Object Matching
    ;

emptyStatement_
    : SemiColon
    ;

expressionStatement
    : {this.notOpenBraceAndNotFunctionAndNotInterface()}? expressionSequence SemiColon?
    ;

ifStatement
    : If '(' expressionSequence ')' statement (Else statement)?
    ;

iterationStatement
    : Do statement While '(' expressionSequence ')' eos                                                                     # DoStatement
    | While '(' expressionSequence ')' statement                                                                            # WhileStatement
    | For '(' expressionSequence? SemiColon expressionSequence? SemiColon expressionSequence? ')' statement                 # ForStatement
    | For '(' forVariableDeclarationList SemiColon expressionSequence? SemiColon expressionSequence? ')' statement # ForVarStatement
    | For '(' singleExpression In expressionSequence ')' statement                                                          # ForInStatement
    | For '(' singleVariableDeclaration In expressionSequence ')' statement                                                 # ForVarInStatement
    | For Await? '(' singleExpression Of expressionSequence (As type_)? ')' statement                            # ForOfStatement
    | For Await? '(' singleVariableDeclaration Of expressionSequence (As type_)? ')' statement            # ForVarOfStatement
    ;

singleVariableDeclaration
    : varModifier variableDeclaration
    ;

// The header of a classic for loop: the modifier belongs to the list, as in the JavaScript grammar
forVariableDeclarationList
    : varModifier variableDeclaration (',' variableDeclaration)*
    ;

varModifier
    : Var
    | Let
    | Const
    ;

continueStatement
    : Continue ({this.notLineTerminator()}? identifier)? eos
    ;

breakStatement
    : Break ({this.notLineTerminator()}? identifier)? eos
    ;

returnStatement
    : Return ({this.notLineTerminator()}? expressionSequence)? eos
    ;

yieldStatement
    : (Yield '*'? | YieldStar) ({this.notLineTerminator()}? expressionSequence)? eos
    ;

withStatement
    : With '(' expressionSequence ')' statement
    ;

switchStatement
    : Switch '(' expressionSequence ')' caseBlock
    ;

caseBlock
    : '{' caseClauses? (defaultClause caseClauses?)? '}'
    ;

caseClauses
    : caseClause+
    ;

caseClause
    : Case expressionSequence ':' statementList?
    ;

defaultClause
    : Default ':' statementList?
    ;

labelledStatement
    : identifier ':' statement
    ;

throwStatement
    : Throw {this.notLineTerminator()}? expressionSequence eos
    ;

tryStatement
    : Try block (catchProduction finallyProduction? | finallyProduction)
    ;

catchProduction
    : Catch ('(' (identifier | arrayLiteral | objectLiteral) typeAnnotation? ')')? block
    ;

finallyProduction
    : Finally block
    ;

debuggerStatement
    : Debugger eos
    ;

functionDeclaration
    : Declare? Async? Function_ '*'? identifier callSignature (('{' functionBody '}') | eos)
    ;

//Ovveride ECMA
classDeclaration
    : decoratorList? (Export Default?)? Declare? Abstract? Class identifier typeParameters? classHeritage classTail
    ;

classHeritage
    : classExtendsClause? implementsClause?
    ;

classTail
    : '{' classElement* '}'
    ;

classExtendsClause
    : Extends (typeReference | singleExpression)
    ;

implementsClause
    : Implements classOrInterfaceTypeList
    ;

// Classes modified
classElement
    : constructorDeclaration
    | Static block
    | decoratorList? propertyMemberDeclaration
    | indexMemberDeclaration
    | statement
    ;

propertyMemberDeclaration
    : propertyMemberBase (getAccessor | setAccessor)                                     # GetterSetterDeclarationExpression
    // Methods and accessors come before the property: a property ends at a line break, so `get`
    // followed by `size(): number;` could be read as two members, and the earlier alternative wins.
    | propertyMemberBase '*'? (propertyName | privateIdentifier) '?'? callSignature (('{' functionBody '}') | eos) # MethodDeclarationExpression
    | propertyMemberBase (getter | setter) callSignature SemiColon                         # AccessorSignatureDeclaration
    | propertyMemberBase (propertyName | privateIdentifier) ('?' | '!')? typeAnnotation? initializer? eos # PropertyDeclarationExpression
    | abstractDeclaration                                                                # AbstractMemberDeclaration
    ;

propertyMemberBase
    : Declare? accessibilityModifier? Declare? Abstract? Static? overrideModifier? Async? ReadOnly? accessorModifier?
    ;
// `override` is a contextual keyword: a lexer token that `identifier` also accepts, like `accessor`
overrideModifier
    : Override
    ;
accessorModifier
    : Accessor
    ;

indexMemberDeclaration
    : indexSignature eos
    ;

generatorMethod
    : (Async {this.notLineTerminator()}?)? '*'? propertyName typeParameters? '(' formalParameterList? ')' typeAnnotation? '{' functionBody '}'
    ;

generatorFunctionDeclaration
    : Async? Function_ '*' identifier? '(' formalParameterList? ')' '{' functionBody '}'
    ;

generatorBlock
    : '{' generatorDefinition (',' generatorDefinition)* ','? '}'
    ;

generatorDefinition
    : '*' iteratorDefinition
    ;

iteratorBlock
    : '{' iteratorDefinition (',' iteratorDefinition)* ','? '}'
    ;

iteratorDefinition
    : '[' singleExpression ']' '(' formalParameterList? ')' '{' functionBody '}'
    ;

classElementName
    : propertyName
    | privateIdentifier
    ;

privateIdentifier
    : '#' identifierName
    ;

formalParameterList
    : formalParameterArg (',' formalParameterArg)* (',' lastFormalParameterArg)? ','?
    | lastFormalParameterArg
    | arrayLiteral                             // ECMAScript 6: Parameter Context Matching
    | objectLiteral (':' formalParameterList)? // ECMAScript 6: Parameter Context Matching
    ;

formalParameterArg
    : decorator* (accessibilityModifier ReadOnly? | ReadOnly)? assignable '?'? typeAnnotation? (
        '=' singleExpression
    )? // ECMAScript 6: Initialization
    ;

lastFormalParameterArg // ECMAScript 6: Rest Parameter
    : Ellipsis identifier typeAnnotation?
    ;

functionBody
    : sourceElements?
    ;

sourceElements
    : sourceElement+
    ;

arrayLiteral
    : ('[' elementList ']')
    ;

// JavaScript supports arrasys like [,,1,2,,].
elementList
    : ','* arrayElement? (','+ arrayElement) * ','* // Yes, everything is optional
    ;

arrayElement // ECMAScript 6: Spread Operator
    : Ellipsis? (singleExpression | identifier) ','?
    ;

objectLiteral
    : '{' (propertyAssignment (',' propertyAssignment)* ','?)? '}'
    ;

// MODIFIED
propertyAssignment
    : propertyName (':' | '=') singleExpression     # PropertyExpressionAssignment
    | '[' singleExpression ']' ':' singleExpression # ComputedPropertyExpressionAssignment
    | getAccessor                                   # PropertyGetter
    | setAccessor                                   # PropertySetter
    | generatorMethod                               # MethodProperty
    | identifierOrKeyWord                           # PropertyShorthand
    | Ellipsis? singleExpression                    # SpreadOperator
    | restParameter                                 # RestParameterInObject
    ;

getAccessor
    : getter '(' ')' typeAnnotation? '{' functionBody '}'
    ;

setAccessor
    : setter '(' formalParameterList? ')' '{' functionBody '}'
    ;

propertyName
    : identifierName
    | StringLiteral
    | numericLiteral
    | '[' singleExpression ']'
    ;

// `f?.()`: the optional marker belongs to the arguments, so a call keeps its two-part shape
arguments
    : '?.'? '(' (argumentList ','?)? ')'
    ;

argumentList
    : argument (',' argument)*
    ;

argument // ECMAScript 6: Spread Operator
    : Ellipsis? (singleExpression | identifier)
    ;

expressionSequence
    : singleExpression (',' singleExpression)*
    ;

singleExpression
    : anonymousFunction                                           # FunctionExpression
    | Class identifier? typeParameters? classHeritage classTail   # ClassExpression
    | singleExpression '?.'? '[' expressionSequence ']'           # MemberIndexExpression
    | singleExpression '?.' '#'? identifierName                    # MemberDotExpression
    | singleExpression '!'? '.' '#'? identifierName typeGeneric?  # MemberDotExpression
    | singleExpression '?' '.' '#'? identifierName typeGeneric?   # MemberDotExpression
    // TypeScript v2.0; a postfix operator, so it binds tighter than every binary operator and `=`
    | singleExpression '!'                                            # NonNullAssertionExpression
    // `createThing<Config>` without a call: an instantiation expression, tried after the comparison
    | singleExpression typeArguments                                  # InstantiationExpression
    // Split to try `new Date()` first, then `new Date`.
    | New identifier typeArguments? arguments                         # NewExpression
    | New singleExpression typeArguments? arguments                   # NewExpression
    | New singleExpression typeArguments?                             # NewExpression
    | singleExpression typeArguments? arguments                       # ArgumentsExpression
    | singleExpression {this.notLineTerminator()}? '++'               # PostIncrementExpression
    | singleExpression {this.notLineTerminator()}? '--'               # PostDecreaseExpression
    | Delete singleExpression                                         # DeleteExpression
    | Void singleExpression                                           # VoidExpression
    | Typeof singleExpression                                         # TypeofExpression
    | '++' singleExpression                                           # PreIncrementExpression
    | '--' singleExpression                                           # PreDecreaseExpression
    | '+' singleExpression                                            # UnaryPlusExpression
    | '-' singleExpression                                            # UnaryMinusExpression
    | '~' singleExpression                                            # BitNotExpression
    | '!' singleExpression                                            # NotExpression
    | Await singleExpression                                          # AwaitExpression
    | <assoc = right> singleExpression '**' singleExpression          # PowerExpression
    | singleExpression ('*' | '/' | '%') singleExpression             # MultiplicativeExpression
    | singleExpression ('+' | '-') singleExpression                   # AdditiveExpression
    | singleExpression '??' singleExpression                          # CoalesceExpression
    | singleExpression ('<<' | '>' '>' | '>' '>' '>') singleExpression # BitShiftExpression
    // `as` and `satisfies` bind like the relational operators, tighter than `?:`, `=` and `&&`
    | singleExpression As asExpression                                # CastAsExpression
    | singleExpression satisfiesClause                                # SatisfiesExpression
    | singleExpression {this.notTypeArgumentsCallAhead()}? ('<' | '>' | '<=' | '>=') singleExpression # RelationalExpression
    | singleExpression Instanceof singleExpression                    # InstanceofExpression
    | singleExpression In singleExpression                            # InExpression
    | singleExpression ('==' | '!=' | '===' | '!==') singleExpression # EqualityExpression
    | singleExpression '&' singleExpression                           # BitAndExpression
    | singleExpression '^' singleExpression                           # BitXOrExpression
    | singleExpression '|' singleExpression                           # BitOrExpression
    | singleExpression '&&' singleExpression                          # LogicalAndExpression
    | singleExpression '||' singleExpression                          # LogicalOrExpression
    | singleExpression '?' singleExpression ':' singleExpression      # TernaryExpression
    | singleExpression '=' singleExpression                           # AssignmentExpression
    | singleExpression assignmentOperator singleExpression            # AssignmentOperatorExpression
    | singleExpression templateStringLiteral                          # TemplateStringExpression     // ECMAScript 6
    | iteratorBlock                                                   # IteratorsExpression          // ECMAScript 6
    | generatorBlock                                                  # GeneratorsExpression         // ECMAScript 6
    | generatorFunctionDeclaration                                    # GeneratorsFunctionExpression // ECMAScript 6
    | yieldStatement                                                  # YieldExpression              // ECMAScript 6
    | This                                                            # ThisExpression
    | privateIdentifier                                               # PrivateNameExpression
    | importMetaExpression                                            # ImportMeta
    | identifierName                                                  # IdentifierExpression
    | Super                                                           # SuperExpression
    | literal                                                         # LiteralExpression
    | arrayLiteral                                                    # ArrayLiteralExpression
    | objectLiteral                                                   # ObjectLiteralExpression
    | {this.isJsx()}? jsxElement                                     # JsxExpression
    | '(' expressionSequence ')'                                      # ParenthesizedExpression
    | typeArguments expressionSequence?                               # GenericTypes
    ;

// `satisfies` is a contextual keyword: a lexer token that `identifier` also accepts, because a predicate
// that is not leftmost is invisible to prediction and made `return g(x)` look like `return satisfies (x)`
satisfiesClause
    : Satisfies type_
    ;
// `import x = require('m')` and `import x = A.B`
importEqualsDeclaration
    : Import identifier '=' (Require '(' StringLiteral ')' | namespaceName) eos
    ;
// `import.meta`: the `meta` property of the module
importMetaExpression
    : Import '.' identifierName
    ;
asExpression
    : Const
    | type_
    ;

assignable
    : identifier
    | keyword
    | arrayLiteral
    | objectLiteral
    ;

anonymousFunction
    : functionDeclaration
    | Async? Function_ '*'? typeParameters? '(' formalParameterList? ')' typeAnnotation? '{' functionBody '}'
    | arrowFunctionDeclaration
    ;

arrowFunctionDeclaration
    : Async? typeParameters? arrowFunctionParameters typeAnnotation? '=>' arrowFunctionBody
    ;

arrowFunctionParameters
    : propertyName
    | '(' formalParameterList? ')'
    ;

// `=> {` always opens a block (ECMAScript), so it is tried first: `{ if (x) {} }` also reads as an
// object literal with a method named `if`
arrowFunctionBody
    : '{' functionBody '}'
    | singleExpression
    ;

assignmentOperator
    : '*='
    | '/='
    | '%='
    | '+='
    | '-='
    | '<<='
    | '>>='
    | '>>>='
    | '&='
    | '^='
    | '|='
    | '**='
    | '??='
    | '||='
    | '&&='
    ;

literal
    : NullLiteral
    | BooleanLiteral
    | StringLiteral
    | templateStringLiteral
    | RegularExpressionLiteral
    | numericLiteral
    | bigintLiteral
    ;

templateStringLiteral
    : BackTick templateStringAtom* BackTick
    ;

templateStringAtom
    : TemplateStringAtom
    | TemplateStringStartExpression singleExpression TemplateCloseBrace
    | TemplateStringEscapeAtom
    ;

numericLiteral
    : DecimalLiteral
    | HexIntegerLiteral
    | OctalIntegerLiteral
    | OctalIntegerLiteral2
    | BinaryIntegerLiteral
    ;

bigintLiteral
    : BigDecimalIntegerLiteral
    | BigHexIntegerLiteral
    | BigOctalIntegerLiteral
    | BigBinaryIntegerLiteral
    ;

getter
    : Get classElementName
    ;

setter
    : Set classElementName
    ;

identifierName
    : identifier
    | reservedWord
    ;

identifier
    : Identifier
    | Async
    | As
    | Is
    | Satisfies
    | Accessor
    | Override
    | Get
    | Set
    | Using
    | Asserts
    | Infer
    | Out
    | Global
    | From
    | Yield
    | Of
    | Any
    | Any
    | Number
    | Boolean
    | String
    | Unique
    | Symbol
    | Never
    | Undefined
    | Object
    | KeyOf
    | TypeAlias
    | Constructor
    | Namespace
    | Abstract
    | Declare
    ;

identifierOrKeyWord
    : identifier
    | TypeAlias
    | Require
    | Module
    ;

reservedWord
    : keyword
    | NullLiteral
    | BooleanLiteral
    ;

keyword
    : Break
    | Do
    | Instanceof
    | Typeof
    | Case
    | Else
    | New
    | Var
    | Catch
    | Finally
    | Return
    | Void
    | Continue
    | For
    | Switch
    | While
    | Debugger
    | Function_
    | This
    | With
    | Default
    | If
    | Throw
    | Delete
    | In
    | Try
    | Class
    | Enum
    | Extends
    | Super
    | Const
    | Export
    | Import
    | Implements
    | Let
    | Private
    | Public
    | Interface
    | Package
    | Protected
    | Static
    | Yield
    | Async
    | Await
    | ReadOnly
    | From
    | As
    | Satisfies
    | Accessor
    | Override
    | Get
    | Set
    | Using
    | Asserts
    | Infer
    | Out
    | Global
    | Require
    | TypeAlias
    | String
    | Boolean
    | Number
    | Module
    ;

// JSX (.tsx and .jsx files only, see the JSX lexer modes)
jsxElement
    : jsxSelfClosingElement
    | jsxOpeningElement (jsxText | jsxElement | jsxExpressionContainer)* jsxClosingElement
    | jsxFragment
    ;

jsxFragment
    : JsxOpenLt JsxTagEnd (jsxText | jsxElement | jsxExpressionContainer)* JsxClosingTagStart JsxClosingTagEnd
    ;

jsxSelfClosingElement
    : JsxOpenLt jsxElementName typeArguments? jsxAttribute* JsxSelfCloseEnd
    ;

jsxOpeningElement
    : JsxOpenLt jsxElementName typeArguments? jsxAttribute* JsxTagEnd
    ;

jsxClosingElement
    : JsxClosingTagStart jsxElementName? JsxClosingTagEnd
    ;

jsxElementName
    : JsxIdentifier ((Dot | Colon) JsxIdentifier)*
    ;

jsxAttribute
    : JsxIdentifier (Colon JsxIdentifier)? (Assign jsxAttributeValue)?
    | jsxSpreadAttribute
    ;

jsxSpreadAttribute
    : OpenBrace Ellipsis singleExpression CloseBrace
    ;

jsxAttributeValue
    : JsxStringLiteral
    | jsxExpressionContainer
    | jsxElement
    ;

jsxExpressionContainer
    : OpenBrace singleExpression? CloseBrace
    ;

jsxText
    : JsxText
    ;

eos
    : SemiColon
    | EOF
    | {this.lineTerminatorAhead()}?
    | {this.closeBrace()}?
    ;

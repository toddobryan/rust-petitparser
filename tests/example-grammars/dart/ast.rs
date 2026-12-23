//! Dart's `ast.dart`: one struct per node, with Dart's field names in snake case (`type` is
//! `r#type`), and an enum for each of Dart's sealed base classes (`DeclarationNode`,
//! `DirectiveNode`, `StatementNode`, `ExpressionNode`, ...), its variants named without the
//! common suffix (`ClassDeclarationNode` is `DeclarationNode::Class`). `Display` gives Dart's
//! `toString`.
//!
//! A node holds a single child node in a `Box` where the types would otherwise be recursive, and
//! an optional one in an `Option<Box<..>>`.

use std::fmt::{self, Display, Formatter};

/// Writes `items` as Dart writes a list: `[a, b]`.
fn list<T: Display>(items: &[T]) -> String {
    let items: Vec<String> = items.iter().map(T::to_string).collect();
    format!("[{}]", items.join(", "))
}

/// Writes `item` as Dart writes a nullable value: `null` when it's absent.
fn opt<T: Display>(item: &Option<T>) -> String {
    match item {
        Some(item) => item.to_string(),
        None => "null".to_string(),
    }
}

/// Implements `Display` for `$node` with `write!`, naming the node `$this`.
macro_rules! display {
    ($node:ident, |$this:ident| $($format:tt)*) => {
        impl Display for $node {
            fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
                let $this = self;
                write!(f, $($format)*)
            }
        }
    };
}

/// An enum standing in for one of Dart's sealed base classes: a variant per node, `From` for each
/// node, and `Display` passed through to the node.
macro_rules! node_enum {
    ($(#[$meta:meta])* $name:ident { $($variant:ident($node:ident)),* $(,)? }) => {
        $(#[$meta])*
        #[derive(Clone, Debug, PartialEq)]
        pub enum $name {
            $($variant($node)),*
        }

        $(
            impl From<$node> for $name {
                fn from(node: $node) -> $name {
                    $name::$variant(node)
                }
            }
        )*

        impl Display for $name {
            fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
                match self {
                    $($name::$variant(node) => node.fmt(f)),*
                }
            }
        }
    };
}

/// An annotation / metadata (`@deprecated`, `@override`, `@Route('/path')`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AnnotationNode {
    pub name: String,
    pub arguments: Vec<ArgumentNode>,
}

impl Display for AnnotationNode {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "AnnotationNode(@{}", self.name)?;
        if !self.arguments.is_empty() {
            write!(f, "({})", list(&self.arguments))?;
        }
        write!(f, ")")
    }
}

// ---------------------------------------------------------------------------
// Declarations & Directives
// ---------------------------------------------------------------------------

node_enum!(
    /// A top-level or class-level declaration: Dart's `DeclarationNode`.
    DeclarationNode {
        Class(ClassDeclarationNode),
        Mixin(MixinDeclarationNode),
        Extension(ExtensionDeclarationNode),
        ExtensionType(ExtensionTypeDeclarationNode),
        Enum(EnumDeclarationNode),
        Function(FunctionDeclarationNode),
        Constructor(ConstructorDeclarationNode),
        Field(FieldDeclarationNode),
        TypeAlias(TypeAliasDeclarationNode),
    }
);

/// A complete Dart compilation unit (source file).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CompilationUnitNode {
    pub hashbang: Option<String>,
    pub directives: Vec<DirectiveNode>,
    pub declarations: Vec<DeclarationNode>,
}

display!(
    CompilationUnitNode,
    |n| "CompilationUnitNode(directives: {}, declarations: {})",
    n.directives.len(),
    n.declarations.len()
);

node_enum!(
    /// A library directive: Dart's `DirectiveNode`.
    DirectiveNode {
        Library(LibraryDirectiveNode),
        PartOf(PartOfDirectiveNode),
        Part(PartDirectiveNode),
        Import(ImportDirectiveNode),
        Export(ExportDirectiveNode),
    }
);

/// A library directive (`library;` or `library foo.bar;`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LibraryDirectiveNode {
    pub name: Option<String>,
}

display!(
    LibraryDirectiveNode,
    |n| "LibraryDirectiveNode({})",
    opt(&n.name)
);

/// A part-of directive (`part of foo;` or `part of 'foo.dart';`).
#[derive(Clone, Debug, PartialEq)]
pub struct PartOfDirectiveNode {
    pub library: String,
}

display!(
    PartOfDirectiveNode,
    |n| "PartOfDirectiveNode({})",
    n.library
);

/// A part directive (`part 'foo.dart';`).
#[derive(Clone, Debug, PartialEq)]
pub struct PartDirectiveNode {
    pub uri: String,
}

display!(PartDirectiveNode, |n| "PartDirectiveNode({})", n.uri);

/// A conditional configuration in a configurable URI (`if (dart.library.io) 'foo.dart'`).
#[derive(Clone, Debug, PartialEq)]
pub struct ConfigurationUriNode {
    pub name: String,
    pub value: Option<String>,
    pub uri: String,
}

impl Display for ConfigurationUriNode {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "ConfigurationUriNode(if ({}", self.name)?;
        if let Some(value) = &self.value {
            write!(f, " == \"{value}\"")?;
        }
        write!(f, ") {})", self.uri)
    }
}

/// An import directive (`import 'foo.dart' deferred as f show a, b;`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ImportDirectiveNode {
    pub uri: String,
    pub configurations: Vec<ConfigurationUriNode>,
    pub is_deferred: bool,
    pub as_name: Option<String>,
    pub combinators: Vec<CombinatorNode>,
}

display!(
    ImportDirectiveNode,
    |n| "ImportDirectiveNode({}, as: {})",
    n.uri,
    opt(&n.as_name)
);

/// An export directive (`export 'foo.dart' show a, b;`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ExportDirectiveNode {
    pub uri: String,
    pub configurations: Vec<ConfigurationUriNode>,
    pub combinators: Vec<CombinatorNode>,
}

display!(ExportDirectiveNode, |n| "ExportDirectiveNode({})", n.uri);

node_enum!(
    /// An import/export combinator (`show` and `hide`): Dart's `CombinatorNode`.
    CombinatorNode {
        Show(ShowCombinatorNode),
        Hide(HideCombinatorNode),
    }
);

impl CombinatorNode {
    /// The identifiers shown or hidden: Dart's `CombinatorNode.identifiers`.
    pub fn identifiers(&self) -> &[String] {
        match self {
            CombinatorNode::Show(node) => &node.identifiers,
            CombinatorNode::Hide(node) => &node.identifiers,
        }
    }
}

/// A show combinator (`show a, b`).
#[derive(Clone, Debug, PartialEq)]
pub struct ShowCombinatorNode {
    pub identifiers: Vec<String>,
}

display!(
    ShowCombinatorNode,
    |n| "ShowCombinatorNode({})",
    list(&n.identifiers)
);

/// A hide combinator (`hide a, b`).
#[derive(Clone, Debug, PartialEq)]
pub struct HideCombinatorNode {
    pub identifiers: Vec<String>,
}

display!(
    HideCombinatorNode,
    |n| "HideCombinatorNode({})",
    list(&n.identifiers)
);

/// A class declaration.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ClassDeclarationNode {
    pub name: String,
    pub modifiers: Vec<String>,
    pub type_parameters: Vec<TypeParameterNode>,
    pub superclass: Option<TypeNode>,
    pub mixins: Vec<TypeNode>,
    pub interfaces: Vec<TypeNode>,
    pub members: Vec<DeclarationNode>,
}

display!(
    ClassDeclarationNode,
    |n| "ClassDeclarationNode({}, modifiers: {})",
    n.name,
    list(&n.modifiers)
);

/// A mixin declaration.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MixinDeclarationNode {
    pub name: String,
    pub is_base: bool,
    pub type_parameters: Vec<TypeParameterNode>,
    pub on_types: Vec<TypeNode>,
    pub interfaces: Vec<TypeNode>,
    pub members: Vec<DeclarationNode>,
}

display!(MixinDeclarationNode, |n| "MixinDeclarationNode({})", n.name);

/// An extension declaration (`extension Foo<T> on Bar { ... }`).
#[derive(Clone, Debug, PartialEq)]
pub struct ExtensionDeclarationNode {
    pub name: Option<String>,
    pub type_parameters: Vec<TypeParameterNode>,
    pub on_type: TypeNode,
    pub members: Vec<DeclarationNode>,
}

display!(
    ExtensionDeclarationNode,
    |n| "ExtensionDeclarationNode({}, on: {})",
    opt(&n.name),
    n.on_type
);

/// An extension type declaration (`extension type Foo(int i) { ... }`).
#[derive(Clone, Debug, PartialEq)]
pub struct ExtensionTypeDeclarationNode {
    pub name: String,
    pub constructor_name: Option<String>,
    pub is_const: bool,
    pub type_parameters: Vec<TypeParameterNode>,
    pub representation_type: TypeNode,
    pub representation_name: String,
    pub interfaces: Vec<TypeNode>,
    pub members: Vec<DeclarationNode>,
}

impl Display for ExtensionTypeDeclarationNode {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "ExtensionTypeDeclarationNode({}", self.name)?;
        if let Some(constructor_name) = &self.constructor_name {
            write!(f, ".{constructor_name}")?;
        }
        write!(
            f,
            ", rep: {} {})",
            self.representation_type, self.representation_name
        )
    }
}

/// An enum declaration (`enum Foo { a, b; void bar() {} }`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EnumDeclarationNode {
    pub name: String,
    pub type_parameters: Vec<TypeParameterNode>,
    pub mixins: Vec<TypeNode>,
    pub interfaces: Vec<TypeNode>,
    pub constants: Vec<EnumConstantNode>,
    pub members: Vec<DeclarationNode>,
}

display!(
    EnumDeclarationNode,
    |n| "EnumDeclarationNode({}, constants: {})",
    n.name,
    list(&n.constants)
);

/// An enum constant entry.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EnumConstantNode {
    pub name: String,
    pub arguments: Vec<ArgumentNode>,
    pub type_arguments: Vec<TypeNode>,
}

display!(EnumConstantNode, |n| "EnumConstantNode({})", n.name);

/// A function or method declaration.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FunctionDeclarationNode {
    pub name: String,
    pub return_type: Option<TypeNode>,
    pub type_parameters: Vec<TypeParameterNode>,
    pub parameters: Vec<ParameterNode>,
    pub body: Option<FunctionBodyNode>,
    pub is_static: bool,
    pub is_abstract: bool,
    pub is_external: bool,
    pub is_getter: bool,
    pub is_setter: bool,
    pub is_operator: bool,
}

display!(
    FunctionDeclarationNode,
    |n| "FunctionDeclarationNode({})",
    n.name
);

/// A constructor declaration.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ConstructorDeclarationNode {
    pub name: String,
    pub constructor_name: Option<String>,
    pub parameters: Vec<ParameterNode>,
    pub initializers: Vec<ConstructorInitializerNode>,
    pub body: Option<FunctionBodyNode>,
    pub is_const: bool,
    pub is_factory: bool,
    pub is_external: bool,
    pub redirected_constructor: Option<String>,
}

impl Display for ConstructorDeclarationNode {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "ConstructorDeclarationNode({}", self.name)?;
        if let Some(constructor_name) = &self.constructor_name {
            write!(f, ".{constructor_name}")?;
        }
        write!(f, ")")
    }
}

node_enum!(
    /// An entry of a constructor's initializer list: Dart's `ConstructorInitializerNode`.
    ConstructorInitializerNode {
        SuperConstructor(SuperConstructorInitializerNode),
        RedirectingConstructor(RedirectingConstructorInitializerNode),
        Field(FieldInitializerNode),
        Assert(AssertInitializerNode),
    }
);

/// A super constructor call in an initializer list (`super(...)` or `super.named(...)`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SuperConstructorInitializerNode {
    pub constructor_name: Option<String>,
    pub arguments: Vec<ArgumentNode>,
}

display!(
    SuperConstructorInitializerNode,
    |n| "SuperConstructorInitializerNode({})",
    opt(&n.constructor_name)
);

/// A redirecting constructor call in an initializer list (`this(...)` or `this.named(...)`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RedirectingConstructorInitializerNode {
    pub constructor_name: Option<String>,
    pub arguments: Vec<ArgumentNode>,
}

display!(
    RedirectingConstructorInitializerNode,
    |n| "RedirectingConstructorInitializerNode({})",
    opt(&n.constructor_name)
);

/// A field initializer in an initializer list (`field = expr` or `this.field = expr`).
#[derive(Clone, Debug, PartialEq)]
pub struct FieldInitializerNode {
    pub field_name: String,
    pub value: Box<ExpressionNode>,
    pub has_this: bool,
}

display!(
    FieldInitializerNode,
    |n| "FieldInitializerNode({} = {})",
    n.field_name,
    n.value
);

/// An assert statement in an initializer list (`assert(...)`).
#[derive(Clone, Debug, PartialEq)]
pub struct AssertInitializerNode {
    pub assert_statement: AssertStatementNode,
}

display!(
    AssertInitializerNode,
    |n| "AssertInitializerNode({})",
    n.assert_statement
);

/// A field or top-level variable declaration.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FieldDeclarationNode {
    pub variables: Vec<VariableDeclaratorNode>,
    pub r#type: Option<TypeNode>,
    pub is_static: bool,
    pub is_final: bool,
    pub is_const: bool,
    pub is_late: bool,
    pub is_covariant: bool,
}

display!(
    FieldDeclarationNode,
    |n| "FieldDeclarationNode({})",
    list(&n.variables)
);

/// An individual variable declarator with an optional initializer (`name = value`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct VariableDeclaratorNode {
    pub name: String,
    pub initializer: Option<Box<ExpressionNode>>,
}

impl Display for VariableDeclaratorNode {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "VariableDeclaratorNode({}", self.name)?;
        if let Some(initializer) = &self.initializer {
            write!(f, " = {initializer}")?;
        }
        write!(f, ")")
    }
}

/// A type alias declaration (`typedef Name<T> = Type;`).
#[derive(Clone, Debug, PartialEq)]
pub struct TypeAliasDeclarationNode {
    pub name: String,
    pub type_parameters: Vec<TypeParameterNode>,
    pub r#type: TypeNode,
}

display!(
    TypeAliasDeclarationNode,
    |n| "TypeAliasDeclarationNode({} = {})",
    n.name,
    n.r#type
);

// ---------------------------------------------------------------------------
// Parameters & Function Bodies
// ---------------------------------------------------------------------------

node_enum!(
    /// A formal parameter: Dart's `ParameterNode`. Both kinds carry all of its fields.
    ParameterNode {
        Simple(SimpleParameterNode),
        FunctionTyped(FunctionTypedParameterNode),
    }
);

/// Reads one of `ParameterNode`'s shared fields from either kind.
macro_rules! parameter_field {
    ($($field:ident: $type:ty),* $(,)?) => {
        impl ParameterNode {
            $(
                pub fn $field(&self) -> &$type {
                    match self {
                        ParameterNode::Simple(node) => &node.$field,
                        ParameterNode::FunctionTyped(node) => &node.$field,
                    }
                }
            )*
        }
    };
}

parameter_field!(
    name: String,
    r#type: Option<TypeNode>,
    default_value: Option<Box<ExpressionNode>>,
    metadata: Vec<AnnotationNode>,
    is_named: bool,
    is_required: bool,
    is_final: bool,
    is_var: bool,
    is_this: bool,
    is_super: bool,
);

/// A simple parameter.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SimpleParameterNode {
    pub name: String,
    pub r#type: Option<TypeNode>,
    pub default_value: Option<Box<ExpressionNode>>,
    pub metadata: Vec<AnnotationNode>,
    pub is_named: bool,
    pub is_required: bool,
    pub is_final: bool,
    pub is_var: bool,
    pub is_this: bool,
    pub is_super: bool,
}

display!(
    SimpleParameterNode,
    |n| "ParameterNode({}, type: {})",
    n.name,
    opt(&n.r#type)
);

/// A function-typed formal parameter (`void callback(int x)`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FunctionTypedParameterNode {
    pub name: String,
    pub r#type: Option<TypeNode>,
    pub parameters: Vec<ParameterNode>,
    pub default_value: Option<Box<ExpressionNode>>,
    pub metadata: Vec<AnnotationNode>,
    pub is_named: bool,
    pub is_required: bool,
    pub is_final: bool,
    pub is_var: bool,
    pub is_this: bool,
    pub is_super: bool,
}

display!(
    FunctionTypedParameterNode,
    |n| "FunctionTypedParameterNode({})",
    n.name
);

node_enum!(
    /// A function body: Dart's `FunctionBodyNode`.
    FunctionBodyNode {
        Block(BlockFunctionBodyNode),
        Expression(ExpressionFunctionBodyNode),
        Empty(EmptyFunctionBodyNode),
    }
);

impl FunctionBodyNode {
    /// Whether the body is `async`: Dart's `FunctionBodyNode.isAsync`.
    pub fn is_async(&self) -> bool {
        match self {
            FunctionBodyNode::Block(node) => node.is_async,
            FunctionBodyNode::Expression(node) => node.is_async,
            FunctionBodyNode::Empty(_) => false,
        }
    }

    /// Whether the body is a generator (`sync*` or `async*`).
    pub fn is_generator(&self) -> bool {
        match self {
            FunctionBodyNode::Block(node) => node.is_generator,
            FunctionBodyNode::Expression(node) => node.is_generator,
            FunctionBodyNode::Empty(_) => false,
        }
    }
}

/// A block function body (`{ ... }`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BlockFunctionBodyNode {
    pub block: BlockStatementNode,
    pub is_async: bool,
    pub is_generator: bool,
}

display!(BlockFunctionBodyNode, |_n| "BlockFunctionBodyNode()");

/// An expression (arrow) function body (`=> expr;`).
#[derive(Clone, Debug, PartialEq)]
pub struct ExpressionFunctionBodyNode {
    pub expression: Box<ExpressionNode>,
    pub is_async: bool,
    pub is_generator: bool,
}

display!(
    ExpressionFunctionBodyNode,
    |n| "ExpressionFunctionBodyNode({})",
    n.expression
);

/// An empty / native / abstract function body (`;`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EmptyFunctionBodyNode;

display!(EmptyFunctionBodyNode, |_n| "EmptyFunctionBodyNode()");

// ---------------------------------------------------------------------------
// Types
// ---------------------------------------------------------------------------

node_enum!(
    /// A type annotation: Dart's `TypeNode`.
    TypeNode {
        Named(NamedTypeNode),
        Record(RecordTypeNode),
        Function(FunctionTypeNode),
    }
);

impl TypeNode {
    /// Whether the type is nullable: Dart's `TypeNode.isNullable`.
    pub fn is_nullable(&self) -> bool {
        match self {
            TypeNode::Named(node) => node.is_nullable,
            TypeNode::Record(node) => node.is_nullable,
            TypeNode::Function(node) => node.is_nullable,
        }
    }
}

/// A named type (`int`, `List<String>`, `prefix.Class?`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NamedTypeNode {
    pub name: String,
    pub type_arguments: Vec<TypeNode>,
    pub is_nullable: bool,
}

impl Display for NamedTypeNode {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "NamedTypeNode({}", self.name)?;
        if !self.type_arguments.is_empty() {
            write!(f, "<{}>", list(&self.type_arguments))?;
        }
        if self.is_nullable {
            write!(f, "?")?;
        }
        write!(f, ")")
    }
}

/// A record type (`(int, String)`, `({int a, String b})`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RecordTypeNode {
    pub positional_fields: Vec<RecordTypeFieldNode>,
    pub named_fields: Vec<RecordTypeFieldNode>,
    pub is_nullable: bool,
}

display!(
    RecordTypeNode,
    |n| "RecordTypeNode(pos: {}, named: {})",
    list(&n.positional_fields),
    list(&n.named_fields)
);

/// A field inside a record type.
#[derive(Clone, Debug, PartialEq)]
pub struct RecordTypeFieldNode {
    pub r#type: TypeNode,
    pub name: Option<String>,
}

impl Display for RecordTypeFieldNode {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "RecordTypeFieldNode({}", self.r#type)?;
        if let Some(name) = &self.name {
            write!(f, " {name}")?;
        }
        write!(f, ")")
    }
}

/// A function type (`int Function(String)`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FunctionTypeNode {
    pub return_type: Option<Box<TypeNode>>,
    pub type_parameters: Vec<TypeParameterNode>,
    pub parameters: Vec<ParameterNode>,
    pub is_nullable: bool,
}

display!(
    FunctionTypeNode,
    |n| "FunctionTypeNode({} Function({}))",
    opt(&n.return_type),
    list(&n.parameters)
);

/// A generic type parameter declaration (`T extends Object`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TypeParameterNode {
    pub name: String,
    pub bound: Option<TypeNode>,
}

impl Display for TypeParameterNode {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "TypeParameterNode({}", self.name)?;
        if let Some(bound) = &self.bound {
            write!(f, " extends {bound}")?;
        }
        write!(f, ")")
    }
}

// ---------------------------------------------------------------------------
// Statements
// ---------------------------------------------------------------------------

node_enum!(
    /// A statement: Dart's `StatementNode`.
    StatementNode {
        Empty(EmptyStatementNode),
        Block(BlockStatementNode),
        Expression(ExpressionStatementNode),
        FunctionDeclaration(FunctionDeclarationStatementNode),
        VariableDeclaration(VariableDeclarationStatementNode),
        PatternVariableDeclaration(PatternVariableDeclarationStatementNode),
        If(IfStatementNode),
        Switch(SwitchStatementNode),
        For(ForStatementNode),
        ForIn(ForInStatementNode),
        While(WhileStatementNode),
        DoWhile(DoWhileStatementNode),
        Try(TryStatementNode),
        Return(ReturnStatementNode),
        Break(BreakStatementNode),
        Continue(ContinueStatementNode),
        Rethrow(RethrowStatementNode),
        Yield(YieldStatementNode),
        Assert(AssertStatementNode),
        Labeled(LabeledStatementNode),
    }
);

/// An empty statement (`;`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EmptyStatementNode;

display!(EmptyStatementNode, |_n| "EmptyStatementNode()");

/// A block statement (`{ ... }`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BlockStatementNode {
    pub statements: Vec<StatementNode>,
}

display!(
    BlockStatementNode,
    |n| "BlockStatementNode({} statements)",
    n.statements.len()
);

/// An expression statement (`expr;`).
#[derive(Clone, Debug, PartialEq)]
pub struct ExpressionStatementNode {
    pub expression: Box<ExpressionNode>,
}

display!(
    ExpressionStatementNode,
    |n| "ExpressionStatementNode({})",
    n.expression
);

/// A function declaration statement (`void foo() {}`).
#[derive(Clone, Debug, PartialEq)]
pub struct FunctionDeclarationStatementNode {
    pub declaration: FunctionDeclarationNode,
}

display!(
    FunctionDeclarationStatementNode,
    |n| "FunctionDeclarationStatementNode({})",
    n.declaration
);

/// A variable declaration statement (`var x = 1;`, `int a, b;`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct VariableDeclarationStatementNode {
    pub variables: Vec<VariableDeclaratorNode>,
    pub r#type: Option<TypeNode>,
    pub is_final: bool,
    pub is_const: bool,
    pub is_late: bool,
    pub is_var: bool,
}

display!(
    VariableDeclarationStatementNode,
    |n| "VariableDeclarationStatementNode({}, type: {})",
    list(&n.variables),
    opt(&n.r#type)
);

/// A pattern variable declaration statement (`var (a, b) = pair;`).
#[derive(Clone, Debug, PartialEq)]
pub struct PatternVariableDeclarationStatementNode {
    pub keyword: String,
    pub pattern: Box<PatternNode>,
    pub expression: Box<ExpressionNode>,
}

display!(
    PatternVariableDeclarationStatementNode,
    |n| "PatternVariableDeclarationStatementNode({} {} = {})",
    n.keyword,
    n.pattern,
    n.expression
);

/// An if statement, with optional pattern matching (`if (x case int y) ...`).
#[derive(Clone, Debug, PartialEq)]
pub struct IfStatementNode {
    pub condition: Box<ExpressionNode>,
    pub case_pattern: Option<Box<PatternNode>>,
    pub when_guard: Option<Box<ExpressionNode>>,
    pub then_branch: Box<StatementNode>,
    pub else_branch: Option<Box<StatementNode>>,
}

display!(
    IfStatementNode,
    |n| "IfStatementNode(cond: {})",
    n.condition
);

/// A switch statement.
#[derive(Clone, Debug, PartialEq)]
pub struct SwitchStatementNode {
    pub expression: Box<ExpressionNode>,
    pub cases: Vec<SwitchPatternCaseNode>,
}

display!(
    SwitchStatementNode,
    |n| "SwitchStatementNode({}, {} cases)",
    n.expression,
    n.cases.len()
);

/// A case group in a switch statement.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SwitchPatternCaseNode {
    pub labels: Vec<String>,
    pub patterns: Vec<PatternNode>,
    pub when_guard: Option<Box<ExpressionNode>>,
    pub is_default: bool,
    pub statements: Vec<StatementNode>,
}

display!(
    SwitchPatternCaseNode,
    |n| "SwitchPatternCaseNode(patterns: {})",
    list(&n.patterns)
);

/// A traditional for loop (`for (init; cond; update) body`).
#[derive(Clone, Debug, PartialEq)]
pub struct ForStatementNode {
    pub initialization: Option<Box<StatementNode>>,
    pub condition: Option<Box<ExpressionNode>>,
    pub updates: Vec<ExpressionNode>,
    pub body: Box<StatementNode>,
}

display!(ForStatementNode, |_n| "ForStatementNode()");

/// A for-in loop (`for (var x in iterable) body`).
#[derive(Clone, Debug, PartialEq)]
pub struct ForInStatementNode {
    pub variable: Option<VariableDeclarationStatementNode>,
    pub pattern: Option<Box<PatternNode>>,
    pub iterable: Box<ExpressionNode>,
    pub body: Box<StatementNode>,
    pub is_async: bool,
}

display!(ForInStatementNode, |_n| "ForInStatementNode()");

/// A while loop.
#[derive(Clone, Debug, PartialEq)]
pub struct WhileStatementNode {
    pub condition: Box<ExpressionNode>,
    pub body: Box<StatementNode>,
}

display!(
    WhileStatementNode,
    |n| "WhileStatementNode({})",
    n.condition
);

/// A do-while loop.
#[derive(Clone, Debug, PartialEq)]
pub struct DoWhileStatementNode {
    pub body: Box<StatementNode>,
    pub condition: Box<ExpressionNode>,
}

display!(
    DoWhileStatementNode,
    |n| "DoWhileStatementNode({})",
    n.condition
);

/// A try-catch-finally statement.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TryStatementNode {
    pub body: BlockStatementNode,
    pub catch_clauses: Vec<CatchClauseNode>,
    pub finally_block: Option<BlockStatementNode>,
}

display!(TryStatementNode, |_n| "TryStatementNode()");

/// A catch or on clause in a try statement.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CatchClauseNode {
    pub exception_type: Option<TypeNode>,
    pub exception_parameter: Option<String>,
    pub stack_trace_parameter: Option<String>,
    pub body: BlockStatementNode,
}

display!(
    CatchClauseNode,
    |n| "CatchClauseNode(on: {})",
    opt(&n.exception_type)
);

/// A return statement (`return expr;`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ReturnStatementNode {
    pub expression: Option<Box<ExpressionNode>>,
}

display!(
    ReturnStatementNode,
    |n| "ReturnStatementNode({})",
    opt(&n.expression)
);

/// A break statement (`break [label];`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BreakStatementNode {
    pub label: Option<String>,
}

display!(
    BreakStatementNode,
    |n| "BreakStatementNode({})",
    opt(&n.label)
);

/// A continue statement (`continue [label];`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ContinueStatementNode {
    pub label: Option<String>,
}

display!(
    ContinueStatementNode,
    |n| "ContinueStatementNode({})",
    opt(&n.label)
);

/// A rethrow statement (`rethrow;`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RethrowStatementNode;

display!(RethrowStatementNode, |_n| "RethrowStatementNode()");

/// A yield statement (`yield expr;` or `yield* expr;`).
#[derive(Clone, Debug, PartialEq)]
pub struct YieldStatementNode {
    pub expression: Box<ExpressionNode>,
    pub is_star: bool,
}

display!(
    YieldStatementNode,
    |n| "YieldStatementNode({}, isStar: {})",
    n.expression,
    n.is_star
);

/// An assert statement (`assert(cond, message);`).
#[derive(Clone, Debug, PartialEq)]
pub struct AssertStatementNode {
    pub condition: Box<ExpressionNode>,
    pub message: Option<Box<ExpressionNode>>,
}

display!(
    AssertStatementNode,
    |n| "AssertStatementNode({})",
    n.condition
);

/// A labeled statement (`label: statement`).
#[derive(Clone, Debug, PartialEq)]
pub struct LabeledStatementNode {
    pub label: String,
    pub statement: Box<StatementNode>,
}

display!(
    LabeledStatementNode,
    |n| "LabeledStatementNode({})",
    n.label
);

// ---------------------------------------------------------------------------
// Patterns (Dart 3)
// ---------------------------------------------------------------------------

node_enum!(
    /// A Dart 3 pattern: Dart's `PatternNode`.
    PatternNode {
        Constant(ConstantPatternNode),
        Variable(VariablePatternNode),
        Wildcard(WildcardPatternNode),
        Relational(RelationalPatternNode),
        Logical(LogicalPatternNode),
        Cast(CastPatternNode),
        NullCheck(NullCheckPatternNode),
        NullAssert(NullAssertPatternNode),
        Parenthesized(ParenthesizedPatternNode),
        List(ListPatternNode),
        Rest(RestPatternNode),
        Map(MapPatternNode),
        Record(RecordPatternNode),
        Object(ObjectPatternNode),
    }
);

/// A constant pattern (literal, identifier, const expression).
#[derive(Clone, Debug, PartialEq)]
pub struct ConstantPatternNode {
    pub expression: Box<ExpressionNode>,
}

display!(
    ConstantPatternNode,
    |n| "ConstantPatternNode({})",
    n.expression
);

/// A variable pattern (`var x`, `final int x`, `int x`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct VariablePatternNode {
    pub name: String,
    pub r#type: Option<TypeNode>,
    pub is_final: bool,
    pub is_var: bool,
}

display!(
    VariablePatternNode,
    |n| "VariablePatternNode({}, type: {})",
    n.name,
    opt(&n.r#type)
);

/// A wildcard pattern (`_` or `int _`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WildcardPatternNode {
    pub r#type: Option<TypeNode>,
}

display!(
    WildcardPatternNode,
    |n| "WildcardPatternNode({})",
    opt(&n.r#type)
);

/// A relational pattern (`> 5`, `<= 10`).
#[derive(Clone, Debug, PartialEq)]
pub struct RelationalPatternNode {
    pub operator: String,
    pub operand: Box<ExpressionNode>,
}

display!(
    RelationalPatternNode,
    |n| "RelationalPatternNode({} {})",
    n.operator,
    n.operand
);

/// A logical-and or logical-or pattern (`p1 && p2`, `p1 || p2`).
#[derive(Clone, Debug, PartialEq)]
pub struct LogicalPatternNode {
    pub left: Box<PatternNode>,
    pub operator: String,
    pub right: Box<PatternNode>,
}

display!(
    LogicalPatternNode,
    |n| "LogicalPatternNode({} {} {})",
    n.left,
    n.operator,
    n.right
);

/// A cast pattern (`pattern as Type`).
#[derive(Clone, Debug, PartialEq)]
pub struct CastPatternNode {
    pub pattern: Box<PatternNode>,
    pub r#type: TypeNode,
}

display!(
    CastPatternNode,
    |n| "CastPatternNode({} as {})",
    n.pattern,
    n.r#type
);

/// A null-check pattern (`pattern?`).
#[derive(Clone, Debug, PartialEq)]
pub struct NullCheckPatternNode {
    pub pattern: Box<PatternNode>,
}

display!(
    NullCheckPatternNode,
    |n| "NullCheckPatternNode({}?)",
    n.pattern
);

/// A null-assert pattern (`pattern!`).
#[derive(Clone, Debug, PartialEq)]
pub struct NullAssertPatternNode {
    pub pattern: Box<PatternNode>,
}

display!(
    NullAssertPatternNode,
    |n| "NullAssertPatternNode({}!)",
    n.pattern
);

/// A parenthesized pattern (`(pattern)`).
#[derive(Clone, Debug, PartialEq)]
pub struct ParenthesizedPatternNode {
    pub pattern: Box<PatternNode>,
}

display!(
    ParenthesizedPatternNode,
    |n| "ParenthesizedPatternNode({})",
    n.pattern
);

/// A list pattern (`[a, b, ...rest]`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ListPatternNode {
    pub type_arguments: Vec<TypeNode>,
    pub elements: Vec<PatternNode>,
}

display!(
    ListPatternNode,
    |n| "ListPatternNode({})",
    list(&n.elements)
);

/// A rest element in a list pattern (`...` or `...rest`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RestPatternNode {
    pub sub_pattern: Option<Box<PatternNode>>,
}

display!(
    RestPatternNode,
    |n| "RestPatternNode({})",
    opt(&n.sub_pattern)
);

/// A map pattern (`{'k': v}`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MapPatternNode {
    pub type_arguments: Vec<TypeNode>,
    pub entries: Vec<MapPatternEntryNode>,
}

display!(MapPatternNode, |n| "MapPatternNode({})", list(&n.entries));

/// A key-value pair in a map pattern.
#[derive(Clone, Debug, PartialEq)]
pub struct MapPatternEntryNode {
    pub key: ExpressionNode,
    pub value: PatternNode,
}

display!(
    MapPatternEntryNode,
    |n| "MapPatternEntryNode({}: {})",
    n.key,
    n.value
);

/// A record pattern (`(a, b)`, `(name: a)`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RecordPatternNode {
    pub fields: Vec<PatternFieldNode>,
}

display!(
    RecordPatternNode,
    |n| "RecordPatternNode({})",
    list(&n.fields)
);

/// An object pattern (`Point(x: var x, y: 0)`).
#[derive(Clone, Debug, PartialEq)]
pub struct ObjectPatternNode {
    pub r#type: TypeNode,
    pub fields: Vec<PatternFieldNode>,
}

display!(
    ObjectPatternNode,
    |n| "ObjectPatternNode({}, fields: {})",
    n.r#type,
    list(&n.fields)
);

/// A field within an object or record pattern.
#[derive(Clone, Debug, PartialEq)]
pub struct PatternFieldNode {
    pub name: Option<String>,
    pub pattern: PatternNode,
}

impl Display for PatternFieldNode {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "PatternFieldNode(")?;
        if let Some(name) = &self.name {
            write!(f, "{name}: ")?;
        }
        write!(f, "{})", self.pattern)
    }
}

// ---------------------------------------------------------------------------
// Expressions
// ---------------------------------------------------------------------------

node_enum!(
    /// An expression: Dart's `ExpressionNode`. Dart's `LiteralNode<T>` subclasses are variants
    /// here too.
    ExpressionNode {
        IntegerLiteral(IntegerLiteralNode),
        DoubleLiteral(DoubleLiteralNode),
        BooleanLiteral(BooleanLiteralNode),
        StringLiteral(StringLiteralNode),
        InterpolatedString(InterpolatedStringNode),
        NullLiteral(NullLiteralNode),
        SymbolLiteral(SymbolLiteralNode),
        Identifier(IdentifierNode),
        Binary(BinaryExpressionNode),
        Unary(UnaryExpressionNode),
        Conditional(ConditionalExpressionNode),
        IfNull(IfNullExpressionNode),
        Cascade(CascadeExpressionNode),
        Invocation(InvocationExpressionNode),
        PropertyAccess(PropertyAccessNode),
        Index(IndexExpressionNode),
        Parenthesized(ParenthesizedExpressionNode),
        This(ThisExpressionNode),
        Super(SuperExpressionNode),
        Throw(ThrowExpressionNode),
        Await(AwaitExpressionNode),
        TypeTest(TypeTestExpressionNode),
        TypeCast(TypeCastExpressionNode),
        Switch(SwitchExpressionNode),
        CollectionLiteral(CollectionLiteralNode),
        RecordLiteral(RecordLiteralNode),
        Function(FunctionExpressionNode),
    }
);

/// An integer literal (`42`, `0xCAFE`).
#[derive(Clone, Debug, PartialEq)]
pub struct IntegerLiteralNode {
    pub value: i64,
}

display!(IntegerLiteralNode, |n| "IntegerLiteralNode({})", n.value);

/// A double literal (`3.14`, `1e-5`). The value shows as Rust's `Debug` writes it (`1.0`,
/// `1e-5`), which is close to Dart's `toString`.
#[derive(Clone, Debug, PartialEq)]
pub struct DoubleLiteralNode {
    pub value: f64,
}

display!(DoubleLiteralNode, |n| "DoubleLiteralNode({:?})", n.value);

/// A boolean literal (`true`, `false`).
#[derive(Clone, Debug, PartialEq)]
pub struct BooleanLiteralNode {
    pub value: bool,
}

display!(BooleanLiteralNode, |n| "BooleanLiteralNode({})", n.value);

/// A string literal (`'hello'`, `"world"`, `r'raw'`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StringLiteralNode {
    pub value: String,
    pub is_raw: bool,
}

display!(
    StringLiteralNode,
    |n| "StringLiteralNode({}, isRaw: {})",
    n.value,
    n.is_raw
);

/// An interpolated string (`'hello $name'`): its literal parts are `StringLiteralNode`s.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct InterpolatedStringNode {
    pub parts: Vec<ExpressionNode>,
}

display!(
    InterpolatedStringNode,
    |n| "InterpolatedStringNode({})",
    list(&n.parts)
);

/// A null literal (`null`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NullLiteralNode;

display!(NullLiteralNode, |_n| "NullLiteralNode()");

/// A symbol literal (`#foo`).
#[derive(Clone, Debug, PartialEq)]
pub struct SymbolLiteralNode {
    pub value: String,
}

display!(SymbolLiteralNode, |n| "SymbolLiteralNode(#{})", n.value);

/// An identifier expression.
#[derive(Clone, Debug, PartialEq)]
pub struct IdentifierNode {
    pub name: String,
}

display!(IdentifierNode, |n| "IdentifierNode({})", n.name);

/// A binary expression (`a + b`, `x && y`, `a = b`).
#[derive(Clone, Debug, PartialEq)]
pub struct BinaryExpressionNode {
    pub left: Box<ExpressionNode>,
    pub operator: String,
    pub right: Box<ExpressionNode>,
}

display!(
    BinaryExpressionNode,
    |n| "BinaryExpressionNode({} {} {})",
    n.left,
    n.operator,
    n.right
);

/// A prefix or postfix unary expression (`-a`, `!b`, `c++`, `d--`).
#[derive(Clone, Debug, PartialEq)]
pub struct UnaryExpressionNode {
    pub operator: String,
    pub operand: Box<ExpressionNode>,
    pub is_prefix: bool,
}

impl Display for UnaryExpressionNode {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        if self.is_prefix {
            write!(f, "UnaryExpressionNode({}{})", self.operator, self.operand)
        } else {
            write!(f, "UnaryExpressionNode({}{})", self.operand, self.operator)
        }
    }
}

/// A ternary conditional expression (`a ? b : c`).
#[derive(Clone, Debug, PartialEq)]
pub struct ConditionalExpressionNode {
    pub condition: Box<ExpressionNode>,
    pub then_expression: Box<ExpressionNode>,
    pub else_expression: Box<ExpressionNode>,
}

display!(
    ConditionalExpressionNode,
    |n| "ConditionalExpressionNode({} ? {} : {})",
    n.condition,
    n.then_expression,
    n.else_expression
);

/// An if-null expression (`a ?? b`).
#[derive(Clone, Debug, PartialEq)]
pub struct IfNullExpressionNode {
    pub left: Box<ExpressionNode>,
    pub right: Box<ExpressionNode>,
}

display!(
    IfNullExpressionNode,
    |n| "IfNullExpressionNode({} ?? {})",
    n.left,
    n.right
);

/// A cascade expression (`a..b()..c = 1`).
#[derive(Clone, Debug, PartialEq)]
pub struct CascadeExpressionNode {
    pub target: Box<ExpressionNode>,
    pub cascade_sections: Vec<ExpressionNode>,
    pub is_null_aware: bool,
}

display!(
    CascadeExpressionNode,
    |n| "CascadeExpressionNode({}, {})",
    n.target,
    list(&n.cascade_sections)
);

/// An invocation expression (`foo(1, a: 2)` or `bar<T>()`).
#[derive(Clone, Debug, PartialEq)]
pub struct InvocationExpressionNode {
    pub target: Box<ExpressionNode>,
    pub type_arguments: Vec<TypeNode>,
    pub arguments: Vec<ArgumentNode>,
}

display!(
    InvocationExpressionNode,
    |n| "InvocationExpressionNode({}({}))",
    n.target,
    list(&n.arguments)
);

/// A function call argument (`expr` or `name: expr`).
#[derive(Clone, Debug, PartialEq)]
pub struct ArgumentNode {
    pub name: Option<String>,
    pub value: ExpressionNode,
}

impl Display for ArgumentNode {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "ArgumentNode(")?;
        if let Some(name) = &self.name {
            write!(f, "{name}: ")?;
        }
        write!(f, "{})", self.value)
    }
}

/// A property access expression (`a.b` or `a?.b`).
#[derive(Clone, Debug, PartialEq)]
pub struct PropertyAccessNode {
    pub target: Box<ExpressionNode>,
    pub property_name: String,
    pub is_null_aware: bool,
}

display!(
    PropertyAccessNode,
    |n| "PropertyAccessNode({}{}{})",
    n.target,
    if n.is_null_aware { "?." } else { "." },
    n.property_name
);

/// An index expression (`a[0]` or `a?[0]`).
#[derive(Clone, Debug, PartialEq)]
pub struct IndexExpressionNode {
    pub target: Box<ExpressionNode>,
    pub index: Box<ExpressionNode>,
    pub is_null_aware: bool,
}

display!(
    IndexExpressionNode,
    |n| "IndexExpressionNode({}{}[{}])",
    n.target,
    if n.is_null_aware { "?" } else { "" },
    n.index
);

/// A parenthesized expression (`(expr)`).
#[derive(Clone, Debug, PartialEq)]
pub struct ParenthesizedExpressionNode {
    pub expression: Box<ExpressionNode>,
}

display!(
    ParenthesizedExpressionNode,
    |n| "ParenthesizedExpressionNode({})",
    n.expression
);

/// A `this` expression.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ThisExpressionNode;

display!(ThisExpressionNode, |_n| "ThisExpressionNode()");

/// A `super` expression.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SuperExpressionNode;

display!(SuperExpressionNode, |_n| "SuperExpressionNode()");

/// A throw expression (`throw expr`).
#[derive(Clone, Debug, PartialEq)]
pub struct ThrowExpressionNode {
    pub expression: Box<ExpressionNode>,
}

display!(
    ThrowExpressionNode,
    |n| "ThrowExpressionNode({})",
    n.expression
);

/// An await expression (`await expr`).
#[derive(Clone, Debug, PartialEq)]
pub struct AwaitExpressionNode {
    pub expression: Box<ExpressionNode>,
}

display!(
    AwaitExpressionNode,
    |n| "AwaitExpressionNode({})",
    n.expression
);

/// A type test expression (`a is T` or `a is! T`).
#[derive(Clone, Debug, PartialEq)]
pub struct TypeTestExpressionNode {
    pub expression: Box<ExpressionNode>,
    pub r#type: TypeNode,
    pub is_negated: bool,
}

display!(
    TypeTestExpressionNode,
    |n| "TypeTestExpressionNode({} is{} {})",
    n.expression,
    if n.is_negated { "!" } else { "" },
    n.r#type
);

/// A type cast expression (`a as T`).
#[derive(Clone, Debug, PartialEq)]
pub struct TypeCastExpressionNode {
    pub expression: Box<ExpressionNode>,
    pub r#type: TypeNode,
}

display!(
    TypeCastExpressionNode,
    |n| "TypeCastExpressionNode({} as {})",
    n.expression,
    n.r#type
);

/// A switch expression (`switch (x) { 1 => 'a', _ => 'b' }`).
#[derive(Clone, Debug, PartialEq)]
pub struct SwitchExpressionNode {
    pub expression: Box<ExpressionNode>,
    pub cases: Vec<SwitchExpressionCaseNode>,
}

display!(
    SwitchExpressionNode,
    |n| "SwitchExpressionNode({}, cases: {})",
    n.expression,
    list(&n.cases)
);

/// A case in a switch expression (`pattern [when guard] => body`).
#[derive(Clone, Debug, PartialEq)]
pub struct SwitchExpressionCaseNode {
    pub pattern: PatternNode,
    pub when_guard: Option<ExpressionNode>,
    pub body: ExpressionNode,
}

display!(
    SwitchExpressionCaseNode,
    |n| "SwitchExpressionCaseNode({} => {})",
    n.pattern,
    n.body
);

/// A collection literal (List, Set, or Map).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CollectionLiteralNode {
    pub type_arguments: Vec<TypeNode>,
    pub elements: Vec<CollectionElementNode>,
    pub is_const: bool,
}

display!(
    CollectionLiteralNode,
    |n| "CollectionLiteralNode({})",
    list(&n.elements)
);

node_enum!(
    /// An element of a collection literal: Dart's `CollectionElementNode`.
    CollectionElementNode {
        Expression(ExpressionElementNode),
        MapEntry(MapEntryElementNode),
        Spread(SpreadElementNode),
        If(IfElementNode),
        For(ForElementNode),
        ForIn(ForInElementNode),
    }
);

/// An expression element in a collection (`[a, b]` or `[?a, ?b]`).
#[derive(Clone, Debug, PartialEq)]
pub struct ExpressionElementNode {
    pub expression: ExpressionNode,
    pub is_null_aware: bool,
}

display!(
    ExpressionElementNode,
    |n| "ExpressionElementNode({}{})",
    if n.is_null_aware { "?" } else { "" },
    n.expression
);

/// A key-value pair element in a map (`{'k': v}` or `{?k: ?v}`).
#[derive(Clone, Debug, PartialEq)]
pub struct MapEntryElementNode {
    pub key: ExpressionNode,
    pub value: ExpressionNode,
    pub is_key_null_aware: bool,
    pub is_value_null_aware: bool,
}

display!(
    MapEntryElementNode,
    |n| "MapEntryElementNode({}{}: {}{})",
    if n.is_key_null_aware { "?" } else { "" },
    n.key,
    if n.is_value_null_aware { "?" } else { "" },
    n.value
);

/// A spread element in a collection (`...list` or `...?list`).
#[derive(Clone, Debug, PartialEq)]
pub struct SpreadElementNode {
    pub expression: ExpressionNode,
    pub is_null_aware: bool,
}

display!(
    SpreadElementNode,
    |n| "SpreadElementNode(...{}{})",
    if n.is_null_aware { "?" } else { "" },
    n.expression
);

/// An if-element in a collection (`if (c) a else b` or `if (x case p) a`).
#[derive(Clone, Debug, PartialEq)]
pub struct IfElementNode {
    pub condition: ExpressionNode,
    pub case_pattern: Option<PatternNode>,
    pub when_guard: Option<ExpressionNode>,
    pub then_element: Box<CollectionElementNode>,
    pub else_element: Option<Box<CollectionElementNode>>,
}

display!(IfElementNode, |n| "IfElementNode({})", n.condition);

/// A traditional for-element in a collection (`for (init; cond; update) element`).
#[derive(Clone, Debug, PartialEq)]
pub struct ForElementNode {
    pub initialization: Option<Box<StatementNode>>,
    pub condition: Option<ExpressionNode>,
    pub updates: Vec<ExpressionNode>,
    pub body: Box<CollectionElementNode>,
}

display!(ForElementNode, |_n| "ForElementNode()");

/// A for-in element in a collection (`for (var x in iterable) element`).
#[derive(Clone, Debug, PartialEq)]
pub struct ForInElementNode {
    pub variable: Option<VariableDeclarationStatementNode>,
    pub pattern: Option<PatternNode>,
    pub iterable: ExpressionNode,
    pub body: Box<CollectionElementNode>,
    pub is_async: bool,
}

display!(ForInElementNode, |_n| "ForInElementNode()");

/// A record literal (`(1, 2)` or `(a: 1, b: 2)`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RecordLiteralNode {
    pub fields: Vec<RecordLiteralFieldNode>,
    pub is_const: bool,
}

display!(
    RecordLiteralNode,
    |n| "RecordLiteralNode({})",
    list(&n.fields)
);

/// A field within a record literal.
#[derive(Clone, Debug, PartialEq)]
pub struct RecordLiteralFieldNode {
    pub name: Option<String>,
    pub value: ExpressionNode,
}

impl Display for RecordLiteralFieldNode {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "RecordLiteralFieldNode(")?;
        if let Some(name) = &self.name {
            write!(f, "{name}: ")?;
        }
        write!(f, "{})", self.value)
    }
}

/// An anonymous function / lambda expression (`(x) => x + 1` or `(x) { ... }`).
#[derive(Clone, Debug, PartialEq)]
pub struct FunctionExpressionNode {
    pub type_parameters: Vec<TypeParameterNode>,
    pub parameters: Vec<ParameterNode>,
    pub body: FunctionBodyNode,
}

display!(
    FunctionExpressionNode,
    |n| "FunctionExpressionNode({})",
    list(&n.parameters)
);

//! Dart's `ast.dart`: one struct per node, with Dart's field names in snake case, and the enums
//! `StatementNode`, `ExpressionNode`, `PatternNode` and `TypeParamNode` standing in for Dart's
//! sealed base classes. `Display` gives Dart's `toString`.
//!
//! A node holds a single expression or pattern in a `Box` and an optional one in an
//! `Option<Box<..>>`. `LambdaNode` boxes its `ArgumentsNode` too, which would otherwise make every
//! `ExpressionNode` as big as a lambda. The variants of `PatternNode` drop Dart's `Match` prefix, so
//! `MatchClassNode` is `PatternNode::Class`.
//!
//! Dart's `ModNode` base class isn't ported: nothing takes "any module", so `ModuleNode`,
//! `InteractiveNode` and `ExpressionModuleNode` are separate structs.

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

// ---------------------------------------------------------------------------
// Modules and root nodes
// ---------------------------------------------------------------------------

/// A standard Python module: a sequence of statements.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ModuleNode {
    pub body: Vec<StatementNode>,
}

display!(
    ModuleNode,
    |n| "ModuleNode(body: {} statements)",
    n.body.len()
);

/// An interactive Python statement sequence.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct InteractiveNode {
    pub body: Vec<StatementNode>,
}

display!(
    InteractiveNode,
    |n| "InteractiveNode(body: {} statements)",
    n.body.len()
);

/// An expression parsed as a top-level module (eval context).
#[derive(Clone, Debug, PartialEq)]
pub struct ExpressionModuleNode {
    pub body: ExpressionNode,
}

display!(ExpressionModuleNode, |n| "ExpressionModuleNode({})", n.body);

// ---------------------------------------------------------------------------
// Statements
// ---------------------------------------------------------------------------

node_enum!(
    /// A Python statement: Dart's `StatementNode`.
    StatementNode {
        FunctionDef(FunctionDefNode),
        AsyncFunctionDef(AsyncFunctionDefNode),
        ClassDef(ClassDefNode),
        Return(ReturnNode),
        Delete(DeleteNode),
        Assign(AssignNode),
        AugAssign(AugAssignNode),
        AnnAssign(AnnAssignNode),
        TypeAlias(TypeAliasNode),
        For(ForNode),
        AsyncFor(AsyncForNode),
        While(WhileNode),
        If(IfNode),
        With(WithNode),
        AsyncWith(AsyncWithNode),
        Match(MatchNode),
        Raise(RaiseNode),
        Try(TryNode),
        TryStar(TryStarNode),
        Assert(AssertNode),
        Import(ImportNode),
        ImportFrom(ImportFromNode),
        Global(GlobalNode),
        Nonlocal(NonlocalNode),
        ExprStatement(ExprStatementNode),
        Pass(PassNode),
        Break(BreakNode),
        Continue(ContinueNode),
    }
);

/// Function definition statement (`def name(params): body`).
#[derive(Clone, Debug, PartialEq)]
pub struct FunctionDefNode {
    pub name: String,
    pub args: ArgumentsNode,
    pub body: Vec<StatementNode>,
    pub decorator_list: Vec<ExpressionNode>,
    pub returns: Option<Box<ExpressionNode>>,
    pub type_params: Vec<TypeParamNode>,
}

display!(
    FunctionDefNode,
    |n| "FunctionDefNode(name: {}, args: {}, body: {})",
    n.name,
    n.args,
    n.body.len()
);

/// Asynchronous function definition statement (`async def name(params): body`).
#[derive(Clone, Debug, PartialEq)]
pub struct AsyncFunctionDefNode {
    pub name: String,
    pub args: ArgumentsNode,
    pub body: Vec<StatementNode>,
    pub decorator_list: Vec<ExpressionNode>,
    pub returns: Option<Box<ExpressionNode>>,
    pub type_params: Vec<TypeParamNode>,
}

display!(
    AsyncFunctionDefNode,
    |n| "AsyncFunctionDefNode(name: {}, args: {}, body: {})",
    n.name,
    n.args,
    n.body.len()
);

/// Class definition statement (`class Name(bases): body`).
#[derive(Clone, Debug, PartialEq)]
pub struct ClassDefNode {
    pub name: String,
    pub bases: Vec<ExpressionNode>,
    pub keywords: Vec<KeywordNode>,
    pub body: Vec<StatementNode>,
    pub decorator_list: Vec<ExpressionNode>,
    pub type_params: Vec<TypeParamNode>,
}

display!(
    ClassDefNode,
    |n| "ClassDefNode(name: {}, bases: {}, body: {})",
    n.name,
    list(&n.bases),
    n.body.len()
);

/// Return statement (`return value`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ReturnNode {
    pub value: Option<Box<ExpressionNode>>,
}

display!(ReturnNode, |n| "ReturnNode({})", opt(&n.value));

/// Delete statement (`del x, y`).
#[derive(Clone, Debug, PartialEq)]
pub struct DeleteNode {
    pub targets: Vec<ExpressionNode>,
}

display!(DeleteNode, |n| "DeleteNode({})", list(&n.targets));

/// Assignment statement (`x = y = 1`).
#[derive(Clone, Debug, PartialEq)]
pub struct AssignNode {
    pub targets: Vec<ExpressionNode>,
    pub value: Box<ExpressionNode>,
}

display!(
    AssignNode,
    |n| "AssignNode(targets: {}, value: {})",
    list(&n.targets),
    n.value
);

/// Augmented assignment statement (`x += 1`).
#[derive(Clone, Debug, PartialEq)]
pub struct AugAssignNode {
    pub target: Box<ExpressionNode>,
    pub operator: String,
    pub value: Box<ExpressionNode>,
}

display!(
    AugAssignNode,
    |n| "AugAssignNode({} {} {})",
    n.target,
    n.operator,
    n.value
);

/// Annotated assignment statement (`x: int = 1`).
#[derive(Clone, Debug, PartialEq)]
pub struct AnnAssignNode {
    pub target: Box<ExpressionNode>,
    pub annotation: Box<ExpressionNode>,
    pub value: Option<Box<ExpressionNode>>,
}

display!(
    AnnAssignNode,
    |n| "AnnAssignNode({}: {} = {})",
    n.target,
    n.annotation,
    opt(&n.value)
);

/// PEP 695 type alias statement (`type X[T] = int`).
#[derive(Clone, Debug, PartialEq)]
pub struct TypeAliasNode {
    pub name: Box<ExpressionNode>,
    pub value: Box<ExpressionNode>,
    pub type_params: Vec<TypeParamNode>,
}

display!(
    TypeAliasNode,
    |n| "TypeAliasNode(name: {}, value: {})",
    n.name,
    n.value
);

/// For loop statement (`for x in iter: body else: orelse`).
#[derive(Clone, Debug, PartialEq)]
pub struct ForNode {
    pub target: Box<ExpressionNode>,
    pub iter: Box<ExpressionNode>,
    pub body: Vec<StatementNode>,
    pub orelse: Vec<StatementNode>,
}

display!(
    ForNode,
    |n| "ForNode(target: {}, in: {}, body: {})",
    n.target,
    n.iter,
    n.body.len()
);

/// Async for loop statement (`async for x in iter: body else: orelse`).
#[derive(Clone, Debug, PartialEq)]
pub struct AsyncForNode {
    pub target: Box<ExpressionNode>,
    pub iter: Box<ExpressionNode>,
    pub body: Vec<StatementNode>,
    pub orelse: Vec<StatementNode>,
}

display!(
    AsyncForNode,
    |n| "AsyncForNode(target: {}, in: {}, body: {})",
    n.target,
    n.iter,
    n.body.len()
);

/// While loop statement (`while test: body else: orelse`).
#[derive(Clone, Debug, PartialEq)]
pub struct WhileNode {
    pub test: Box<ExpressionNode>,
    pub body: Vec<StatementNode>,
    pub orelse: Vec<StatementNode>,
}

display!(
    WhileNode,
    |n| "WhileNode(test: {}, body: {})",
    n.test,
    n.body.len()
);

/// If statement (`if test: body elif ... else: orelse`). An `elif` is an `IfNode` alone in the
/// `orelse` of the one before it.
#[derive(Clone, Debug, PartialEq)]
pub struct IfNode {
    pub test: Box<ExpressionNode>,
    pub body: Vec<StatementNode>,
    pub orelse: Vec<StatementNode>,
}

display!(
    IfNode,
    |n| "IfNode(test: {}, body: {})",
    n.test,
    n.body.len()
);

/// With statement (`with item1, item2: body`).
#[derive(Clone, Debug, PartialEq)]
pub struct WithNode {
    pub items: Vec<WithItemNode>,
    pub body: Vec<StatementNode>,
}

display!(
    WithNode,
    |n| "WithNode(items: {}, body: {})",
    list(&n.items),
    n.body.len()
);

/// Async with statement (`async with item1: body`).
#[derive(Clone, Debug, PartialEq)]
pub struct AsyncWithNode {
    pub items: Vec<WithItemNode>,
    pub body: Vec<StatementNode>,
}

display!(
    AsyncWithNode,
    |n| "AsyncWithNode(items: {}, body: {})",
    list(&n.items),
    n.body.len()
);

/// Pattern match statement (`match subject: case ...`).
#[derive(Clone, Debug, PartialEq)]
pub struct MatchNode {
    pub subject: Box<ExpressionNode>,
    pub cases: Vec<MatchCaseNode>,
}

display!(
    MatchNode,
    |n| "MatchNode(subject: {}, cases: {})",
    n.subject,
    n.cases.len()
);

/// Raise statement (`raise exc from cause`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RaiseNode {
    pub exc: Option<Box<ExpressionNode>>,
    pub cause: Option<Box<ExpressionNode>>,
}

display!(
    RaiseNode,
    |n| "RaiseNode(exc: {}, cause: {})",
    opt(&n.exc),
    opt(&n.cause)
);

/// Try statement (`try: ... except: ... else: ... finally: ...`).
#[derive(Clone, Debug, PartialEq)]
pub struct TryNode {
    pub body: Vec<StatementNode>,
    pub handlers: Vec<ExceptHandlerNode>,
    pub orelse: Vec<StatementNode>,
    pub finalbody: Vec<StatementNode>,
}

display!(
    TryNode,
    |n| "TryNode(body: {}, handlers: {})",
    n.body.len(),
    n.handlers.len()
);

/// Try-star statement (`try: ... except* ExceptionGroup: ...`).
#[derive(Clone, Debug, PartialEq)]
pub struct TryStarNode {
    pub body: Vec<StatementNode>,
    pub handlers: Vec<ExceptHandlerNode>,
    pub orelse: Vec<StatementNode>,
    pub finalbody: Vec<StatementNode>,
}

display!(
    TryStarNode,
    |n| "TryStarNode(body: {}, handlers: {})",
    n.body.len(),
    n.handlers.len()
);

/// Assert statement (`assert test, msg`).
#[derive(Clone, Debug, PartialEq)]
pub struct AssertNode {
    pub test: Box<ExpressionNode>,
    pub msg: Option<Box<ExpressionNode>>,
}

display!(
    AssertNode,
    |n| "AssertNode(test: {}, msg: {})",
    n.test,
    opt(&n.msg)
);

/// Import statement (`import a, b as c`).
#[derive(Clone, Debug, PartialEq)]
pub struct ImportNode {
    pub names: Vec<AliasNode>,
}

display!(ImportNode, |n| "ImportNode({})", list(&n.names));

/// From-import statement (`from module import a, b`). `level` counts the leading dots.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ImportFromNode {
    pub module: Option<String>,
    pub names: Vec<AliasNode>,
    pub level: usize,
}

display!(
    ImportFromNode,
    |n| "ImportFromNode(module: {}, names: {}, level: {})",
    opt(&n.module),
    list(&n.names),
    n.level
);

/// Global statement (`global x, y`).
#[derive(Clone, Debug, PartialEq)]
pub struct GlobalNode {
    pub names: Vec<String>,
}

display!(GlobalNode, |n| "GlobalNode({})", list(&n.names));

/// Nonlocal statement (`nonlocal x, y`).
#[derive(Clone, Debug, PartialEq)]
pub struct NonlocalNode {
    pub names: Vec<String>,
}

display!(NonlocalNode, |n| "NonlocalNode({})", list(&n.names));

/// An expression used as a statement.
#[derive(Clone, Debug, PartialEq)]
pub struct ExprStatementNode {
    pub value: Box<ExpressionNode>,
}

display!(ExprStatementNode, |n| "ExprStatementNode({})", n.value);

/// Pass statement.
#[derive(Clone, Debug, PartialEq)]
pub struct PassNode;

display!(PassNode, |_n| "PassNode()");

/// Break statement.
#[derive(Clone, Debug, PartialEq)]
pub struct BreakNode;

display!(BreakNode, |_n| "BreakNode()");

/// Continue statement.
#[derive(Clone, Debug, PartialEq)]
pub struct ContinueNode;

display!(ContinueNode, |_n| "ContinueNode()");

// ---------------------------------------------------------------------------
// Expressions
// ---------------------------------------------------------------------------

node_enum!(
    /// A Python expression: Dart's `ExpressionNode`.
    ExpressionNode {
        BoolOp(BoolOpNode),
        NamedExpr(NamedExprNode),
        BinOp(BinOpNode),
        UnaryOp(UnaryOpNode),
        Lambda(LambdaNode),
        IfExp(IfExpNode),
        Dict(DictNode),
        Set(SetNode),
        ListComp(ListCompNode),
        SetComp(SetCompNode),
        DictComp(DictCompNode),
        GeneratorExp(GeneratorExpNode),
        Await(AwaitNode),
        Yield(YieldNode),
        YieldFrom(YieldFromNode),
        Compare(CompareNode),
        Call(CallNode),
        FormattedValue(FormattedValueNode),
        JoinedStr(JoinedStrNode),
        Constant(ConstantNode),
        Attribute(AttributeNode),
        Subscript(SubscriptNode),
        Starred(StarredNode),
        Name(NameNode),
        List(ListNode),
        Tuple(TupleNode),
        Slice(SliceNode),
    }
);

/// Boolean operation (`a and b`, `a or b`), with all the operands of one operator.
#[derive(Clone, Debug, PartialEq)]
pub struct BoolOpNode {
    pub operator: String,
    pub values: Vec<ExpressionNode>,
}

display!(
    BoolOpNode,
    |n| "BoolOpNode({}, {})",
    n.operator,
    list(&n.values)
);

/// Assignment expression (`x := value`).
#[derive(Clone, Debug, PartialEq)]
pub struct NamedExprNode {
    pub target: Box<ExpressionNode>,
    pub value: Box<ExpressionNode>,
}

display!(
    NamedExprNode,
    |n| "NamedExprNode({} := {})",
    n.target,
    n.value
);

/// Binary operation (`a + b`).
#[derive(Clone, Debug, PartialEq)]
pub struct BinOpNode {
    pub left: Box<ExpressionNode>,
    pub operator: String,
    pub right: Box<ExpressionNode>,
}

display!(
    BinOpNode,
    |n| "BinOpNode({} {} {})",
    n.left,
    n.operator,
    n.right
);

/// Unary operation (`-x`, `not x`).
#[derive(Clone, Debug, PartialEq)]
pub struct UnaryOpNode {
    pub operator: String,
    pub operand: Box<ExpressionNode>,
}

display!(UnaryOpNode, |n| "UnaryOpNode({} {})", n.operator, n.operand);

/// Lambda expression (`lambda args: body`).
#[derive(Clone, Debug, PartialEq)]
pub struct LambdaNode {
    pub args: Box<ArgumentsNode>,
    pub body: Box<ExpressionNode>,
}

display!(LambdaNode, |n| "LambdaNode({}: {})", n.args, n.body);

/// Conditional expression (`body if test else orelse`).
#[derive(Clone, Debug, PartialEq)]
pub struct IfExpNode {
    pub test: Box<ExpressionNode>,
    pub body: Box<ExpressionNode>,
    pub orelse: Box<ExpressionNode>,
}

display!(
    IfExpNode,
    |n| "IfExpNode({} if {} else {})",
    n.body,
    n.test,
    n.orelse
);

/// Dictionary display (`{k: v, **rest}`). A `**rest` entry has no key.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DictNode {
    pub keys: Vec<Option<ExpressionNode>>,
    pub values: Vec<ExpressionNode>,
}

display!(DictNode, |n| "DictNode(pairs: {})", n.values.len());

/// Set display (`{a, b}`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SetNode {
    pub elements: Vec<ExpressionNode>,
}

display!(SetNode, |n| "SetNode({})", list(&n.elements));

/// List comprehension (`[x for x in xs]`).
#[derive(Clone, Debug, PartialEq)]
pub struct ListCompNode {
    pub element: Box<ExpressionNode>,
    pub generators: Vec<ComprehensionNode>,
}

display!(
    ListCompNode,
    |n| "ListCompNode({}, {})",
    n.element,
    list(&n.generators)
);

/// Set comprehension (`{x for x in xs}`).
#[derive(Clone, Debug, PartialEq)]
pub struct SetCompNode {
    pub element: Box<ExpressionNode>,
    pub generators: Vec<ComprehensionNode>,
}

display!(
    SetCompNode,
    |n| "SetCompNode({}, {})",
    n.element,
    list(&n.generators)
);

/// Dictionary comprehension (`{k: v for k, v in items}`).
#[derive(Clone, Debug, PartialEq)]
pub struct DictCompNode {
    pub key: Box<ExpressionNode>,
    pub value: Box<ExpressionNode>,
    pub generators: Vec<ComprehensionNode>,
}

display!(
    DictCompNode,
    |n| "DictCompNode({}: {}, {})",
    n.key,
    n.value,
    list(&n.generators)
);

/// Generator expression (`(x for x in xs)`).
#[derive(Clone, Debug, PartialEq)]
pub struct GeneratorExpNode {
    pub element: Box<ExpressionNode>,
    pub generators: Vec<ComprehensionNode>,
}

display!(
    GeneratorExpNode,
    |n| "GeneratorExpNode({}, {})",
    n.element,
    list(&n.generators)
);

/// Await expression (`await value`).
#[derive(Clone, Debug, PartialEq)]
pub struct AwaitNode {
    pub value: Box<ExpressionNode>,
}

display!(AwaitNode, |n| "AwaitNode({})", n.value);

/// Yield expression (`yield value`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct YieldNode {
    pub value: Option<Box<ExpressionNode>>,
}

display!(YieldNode, |n| "YieldNode({})", opt(&n.value));

/// Yield-from expression (`yield from value`).
#[derive(Clone, Debug, PartialEq)]
pub struct YieldFromNode {
    pub value: Box<ExpressionNode>,
}

display!(YieldFromNode, |n| "YieldFromNode({})", n.value);

/// Comparison, possibly chained (`a < b <= c`): one operator per comparator.
#[derive(Clone, Debug, PartialEq)]
pub struct CompareNode {
    pub left: Box<ExpressionNode>,
    pub operators: Vec<String>,
    pub comparators: Vec<ExpressionNode>,
}

display!(
    CompareNode,
    |n| "CompareNode({}, ops: {}, comps: {})",
    n.left,
    list(&n.operators),
    list(&n.comparators)
);

/// Function call (`function(args, keywords)`).
#[derive(Clone, Debug, PartialEq)]
pub struct CallNode {
    pub function: Box<ExpressionNode>,
    pub args: Vec<ExpressionNode>,
    pub keywords: Vec<KeywordNode>,
}

display!(
    CallNode,
    |n| "CallNode({}, args: {}, kw: {})",
    n.function,
    list(&n.args),
    list(&n.keywords)
);

/// A replacement field in an f-string (`{value!conversion:format_spec}`).
#[derive(Clone, Debug, PartialEq)]
pub struct FormattedValueNode {
    pub value: Box<ExpressionNode>,
    pub conversion: Option<String>,
    pub format_spec: Option<String>,
}

display!(
    FormattedValueNode,
    |n| "FormattedValueNode({}, conv: {}, spec: {})",
    n.value,
    opt(&n.conversion),
    opt(&n.format_spec)
);

/// An f-string: its literal parts and replacement fields, in order.
#[derive(Clone, Debug, PartialEq)]
pub struct JoinedStrNode {
    pub values: Vec<ExpressionNode>,
}

display!(JoinedStrNode, |n| "JoinedStrNode({})", list(&n.values));

/// A constant: Dart's `Object?` value.
#[derive(Clone, Debug, PartialEq)]
pub enum ConstantValue {
    /// `None` and the ellipsis `...`, which Dart's grammar both map to `null`.
    None,
    Bool(bool),
    Int(i64),
    Float(f64),
    /// A string, or a complex number's source text (`3j`), as Dart keeps it.
    Str(String),
}

impl Display for ConstantValue {
    /// As Dart writes the value, except that a float is written the way Rust's `Debug` writes it,
    /// which can differ from Dart's (`1e-5` where Dart writes `0.00001`).
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            ConstantValue::None => write!(f, "null"),
            ConstantValue::Bool(value) => write!(f, "{value}"),
            ConstantValue::Int(value) => write!(f, "{value}"),
            ConstantValue::Float(value) => write!(f, "{value:?}"),
            ConstantValue::Str(value) => write!(f, "{value}"),
        }
    }
}

/// A literal constant (`42`, `"text"`, `True`, `None`).
#[derive(Clone, Debug, PartialEq)]
pub struct ConstantNode {
    pub value: ConstantValue,
}

display!(ConstantNode, |n| "ConstantNode({})", n.value);

/// Attribute access (`value.attribute`).
#[derive(Clone, Debug, PartialEq)]
pub struct AttributeNode {
    pub value: Box<ExpressionNode>,
    pub attribute: String,
}

display!(
    AttributeNode,
    |n| "AttributeNode({}.{})",
    n.value,
    n.attribute
);

/// Subscript (`value[slice]`).
#[derive(Clone, Debug, PartialEq)]
pub struct SubscriptNode {
    pub value: Box<ExpressionNode>,
    pub slice: Box<ExpressionNode>,
}

display!(SubscriptNode, |n| "SubscriptNode({}[{}])", n.value, n.slice);

/// Starred expression (`*value`).
#[derive(Clone, Debug, PartialEq)]
pub struct StarredNode {
    pub value: Box<ExpressionNode>,
}

display!(StarredNode, |n| "StarredNode(*{})", n.value);

/// A name (`x`).
#[derive(Clone, Debug, PartialEq)]
pub struct NameNode {
    pub id: String,
}

display!(NameNode, |n| "NameNode({})", n.id);

/// List display (`[a, b]`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ListNode {
    pub elements: Vec<ExpressionNode>,
}

display!(ListNode, |n| "ListNode({})", list(&n.elements));

/// Tuple (`(a, b)` or `a, b`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TupleNode {
    pub elements: Vec<ExpressionNode>,
}

display!(TupleNode, |n| "TupleNode({})", list(&n.elements));

/// Slice (`lower:upper:step`), inside a subscript.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SliceNode {
    pub lower: Option<Box<ExpressionNode>>,
    pub upper: Option<Box<ExpressionNode>>,
    pub step: Option<Box<ExpressionNode>>,
}

display!(
    SliceNode,
    |n| "SliceNode({}:{}:{})",
    opt(&n.lower),
    opt(&n.upper),
    opt(&n.step)
);

// ---------------------------------------------------------------------------
// Match patterns (Python 3.10+)
// ---------------------------------------------------------------------------

node_enum!(
    /// A pattern in a `case`: Dart's `PatternNode`.
    PatternNode {
        Value(MatchValueNode),
        Singleton(MatchSingletonNode),
        Sequence(MatchSequenceNode),
        Mapping(MatchMappingNode),
        Class(MatchClassNode),
        Star(MatchStarNode),
        As(MatchAsNode),
        Or(MatchOrNode),
    }
);

/// A pattern compared by value (`42`, `"text"`, `Color.RED`).
#[derive(Clone, Debug, PartialEq)]
pub struct MatchValueNode {
    pub value: Box<ExpressionNode>,
}

display!(MatchValueNode, |n| "MatchValueNode({})", n.value);

/// A pattern compared by identity: `None` (`value` is `None`), `True` or `False`.
#[derive(Clone, Debug, PartialEq)]
pub struct MatchSingletonNode {
    pub value: Option<bool>,
}

display!(
    MatchSingletonNode,
    |n| "MatchSingletonNode({})",
    opt(&n.value)
);

/// A sequence pattern (`[a, *rest]`, `(a, b)`).
#[derive(Clone, Debug, PartialEq)]
pub struct MatchSequenceNode {
    pub patterns: Vec<PatternNode>,
}

display!(
    MatchSequenceNode,
    |n| "MatchSequenceNode({})",
    list(&n.patterns)
);

/// A mapping pattern (`{"key": pattern, **rest}`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MatchMappingNode {
    pub keys: Vec<ExpressionNode>,
    pub patterns: Vec<PatternNode>,
    pub rest: Option<String>,
}

display!(
    MatchMappingNode,
    |n| "MatchMappingNode(keys: {}, patterns: {}, rest: {})",
    list(&n.keys),
    list(&n.patterns),
    opt(&n.rest)
);

/// A class pattern (`Point(x, y=0)`).
#[derive(Clone, Debug, PartialEq)]
pub struct MatchClassNode {
    pub cls: Box<ExpressionNode>,
    pub patterns: Vec<PatternNode>,
    pub kwd_attrs: Vec<String>,
    pub kwd_patterns: Vec<PatternNode>,
}

display!(
    MatchClassNode,
    |n| "MatchClassNode(cls: {}, patterns: {})",
    n.cls,
    list(&n.patterns)
);

/// A star pattern in a sequence (`*rest`). The grammar also uses it for the wildcard `_`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MatchStarNode {
    pub name: Option<String>,
}

display!(MatchStarNode, |n| "MatchStarNode({})", opt(&n.name));

/// A capture (`name`) or an as-pattern (`pattern as name`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MatchAsNode {
    pub pattern: Option<Box<PatternNode>>,
    pub name: Option<String>,
}

display!(
    MatchAsNode,
    |n| "MatchAsNode(pattern: {}, as: {})",
    opt(&n.pattern),
    opt(&n.name)
);

/// An or-pattern (`1 | 2`).
#[derive(Clone, Debug, PartialEq)]
pub struct MatchOrNode {
    pub patterns: Vec<PatternNode>,
}

display!(MatchOrNode, |n| "MatchOrNode({})", list(&n.patterns));

// ---------------------------------------------------------------------------
// Auxiliary elements
// ---------------------------------------------------------------------------

/// One parameter (`name: annotation`).
#[derive(Clone, Debug, PartialEq)]
pub struct ArgNode {
    pub arg: String,
    pub annotation: Option<Box<ExpressionNode>>,
}

impl Display for ArgNode {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match &self.annotation {
            Some(annotation) => write!(f, "ArgNode({}: {annotation})", self.arg),
            None => write!(f, "ArgNode({})", self.arg),
        }
    }
}

/// A parameter list. `defaults` belong to the last of `posonlyargs` and `args`; `kw_defaults` has
/// one entry, maybe `None`, for each of `kwonlyargs`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ArgumentsNode {
    pub posonlyargs: Vec<ArgNode>,
    pub args: Vec<ArgNode>,
    pub vararg: Option<ArgNode>,
    pub kwonlyargs: Vec<ArgNode>,
    pub kw_defaults: Vec<Option<ExpressionNode>>,
    pub kwarg: Option<ArgNode>,
    pub defaults: Vec<ExpressionNode>,
}

display!(
    ArgumentsNode,
    |n| "ArgumentsNode(pos: {}, defaults: {})",
    list(&n.args),
    list(&n.defaults)
);

/// A keyword argument (`arg=value`), or `**value` when `arg` is `None`.
#[derive(Clone, Debug, PartialEq)]
pub struct KeywordNode {
    pub arg: Option<String>,
    pub value: Box<ExpressionNode>,
}

impl Display for KeywordNode {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match &self.arg {
            Some(arg) => write!(f, "KeywordNode({arg}={})", self.value),
            None => write!(f, "KeywordNode(**{})", self.value),
        }
    }
}

/// One `for` clause of a comprehension, with its `if`s.
#[derive(Clone, Debug, PartialEq)]
pub struct ComprehensionNode {
    pub target: Box<ExpressionNode>,
    pub iter: Box<ExpressionNode>,
    pub ifs: Vec<ExpressionNode>,
    pub is_async: bool,
}

display!(
    ComprehensionNode,
    |n| "ComprehensionNode({}for {} in {})",
    if n.is_async { "async " } else { "" },
    n.target,
    n.iter
);

/// An `except` clause. Dart's field `type` is `r#type` here. In an `except*` clause, `name`
/// starts with `*`, which is how the grammar tells a `TryStarNode`.
#[derive(Clone, Debug, PartialEq)]
pub struct ExceptHandlerNode {
    pub r#type: Option<Box<ExpressionNode>>,
    pub name: Option<String>,
    pub body: Vec<StatementNode>,
}

display!(
    ExceptHandlerNode,
    |n| "ExceptHandlerNode(type: {}, as: {})",
    opt(&n.r#type),
    opt(&n.name)
);

/// A `case` clause of a `match`.
#[derive(Clone, Debug, PartialEq)]
pub struct MatchCaseNode {
    pub pattern: PatternNode,
    pub guard: Option<Box<ExpressionNode>>,
    pub body: Vec<StatementNode>,
}

display!(
    MatchCaseNode,
    |n| "MatchCaseNode(pattern: {}, guard: {})",
    n.pattern,
    opt(&n.guard)
);

/// One item of a `with` (`context_expr as optional_vars`).
#[derive(Clone, Debug, PartialEq)]
pub struct WithItemNode {
    pub context_expr: Box<ExpressionNode>,
    pub optional_vars: Option<Box<ExpressionNode>>,
}

display!(
    WithItemNode,
    |n| "WithItemNode({} as {})",
    n.context_expr,
    opt(&n.optional_vars)
);

/// One imported name (`name as asname`).
#[derive(Clone, Debug, PartialEq)]
pub struct AliasNode {
    pub name: String,
    pub asname: Option<String>,
}

impl Display for AliasNode {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match &self.asname {
            Some(asname) => write!(f, "AliasNode({} as {asname})", self.name),
            None => write!(f, "AliasNode({})", self.name),
        }
    }
}

node_enum!(
    /// A PEP 695 type parameter: Dart's `TypeParamNode`.
    TypeParamNode {
        TypeVar(TypeVarParamNode),
        ParamSpec(ParamSpecNode),
        TypeVarTuple(TypeVarTupleNode),
    }
);

/// A type variable (`T: bound = default`).
#[derive(Clone, Debug, PartialEq)]
pub struct TypeVarParamNode {
    pub name: String,
    pub bound: Option<Box<ExpressionNode>>,
    pub default_value: Option<Box<ExpressionNode>>,
}

display!(TypeVarParamNode, |n| "TypeVarParamNode({})", n.name);

/// A parameter specification (`**P`).
#[derive(Clone, Debug, PartialEq)]
pub struct ParamSpecNode {
    pub name: String,
    pub default_value: Option<Box<ExpressionNode>>,
}

display!(ParamSpecNode, |n| "ParamSpecNode({})", n.name);

/// A type variable tuple (`*Ts`).
#[derive(Clone, Debug, PartialEq)]
pub struct TypeVarTupleNode {
    pub name: String,
    pub default_value: Option<Box<ExpressionNode>>,
}

display!(TypeVarTupleNode, |n| "TypeVarTupleNode({})", n.name);

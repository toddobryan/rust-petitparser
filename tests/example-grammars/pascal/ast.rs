//! Dart's `ast.dart`: one struct per node, with Dart's field names in snake case (`type` is
//! `r#type`), and the enums `TypeNode`, `StatementNode`, `ExpressionNode` and `SubroutineNode`
//! standing in for Dart's sealed base classes and for `BlockNode.subroutines`' `PascalNode`.
//!
//! Dart's `PascalNode` base class, which every node extends, is `PascalNode<'a>` here: a reference
//! to any node, with a variant per node. `children` and `accept` live on it and on each node.
//! Dart's `accept(visitor, [context])` takes the context as `Option<&C>`, and a `PascalVisitor`
//! takes `&mut self`, so it can collect what it visits.
//!
//! Dart's `StatementNode.label` is a field of each statement here; `StatementNode::label` reads
//! it from any of them.

use std::fmt::{self, Display, Formatter};

/// A literal's value: Dart's `Object?`, which holds `null` (`nil`), a `bool`, an `int`, a
/// `double` or a `String`.
#[derive(Clone, Debug, PartialEq)]
pub enum LiteralValue {
    Nil,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(String),
}

impl LiteralValue {
    /// The value of a number: Dart's `num.parse`, an `int` when the text is one, else a `double`.
    pub fn parse_number(text: &str) -> LiteralValue {
        match text.parse::<i64>() {
            Ok(int) => LiteralValue::Int(int),
            Err(_) => LiteralValue::Float(text.parse::<f64>().unwrap()),
        }
    }
}

/// Dart's `toString`, except that a float shows as Rust's `Debug` writes it (`1.0`, `1e21`).
impl Display for LiteralValue {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            LiteralValue::Nil => write!(f, "null"),
            LiteralValue::Bool(value) => write!(f, "{value}"),
            LiteralValue::Int(value) => write!(f, "{value}"),
            LiteralValue::Float(value) => write!(f, "{value:?}"),
            LiteralValue::Str(value) => write!(f, "{value}"),
        }
    }
}

/// An enum standing in for one of Dart's sealed base classes: a variant per node, `From` for each
/// node, and `From<&enum>` for `PascalNode`.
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

        impl<'a> From<&'a $name> for PascalNode<'a> {
            fn from(node: &'a $name) -> PascalNode<'a> {
                match node {
                    $($name::$variant(node) => PascalNode::from(node)),*
                }
            }
        }
    };
}

/// `PascalNode`, `PascalVisitor`, and `accept` and `From` for each node.
macro_rules! nodes {
    ($($variant:ident($node:ident) => $visit:ident),* $(,)?) => {
        /// Any node: Dart's `PascalNode`, as a reference.
        #[derive(Clone, Copy, Debug, PartialEq)]
        pub enum PascalNode<'a> {
            $($variant(&'a $node)),*
        }

        /// Dart's `PascalVisitor`: a method per node.
        pub trait PascalVisitor<R, C> {
            $(fn $visit(&mut self, node: &$node, context: Option<&C>) -> R;)*
        }

        impl<'a> PascalNode<'a> {
            /// Calls the visitor's method for this node.
            pub fn accept<R, C>(
                self,
                visitor: &mut impl PascalVisitor<R, C>,
                context: Option<&C>,
            ) -> R {
                match self {
                    $(PascalNode::$variant(node) => visitor.$visit(node, context)),*
                }
            }

            /// The node's direct children.
            pub fn children(self) -> Vec<PascalNode<'a>> {
                match self {
                    $(PascalNode::$variant(node) => node.children()),*
                }
            }
        }

        $(
            impl<'a> From<&'a $node> for PascalNode<'a> {
                fn from(node: &'a $node) -> PascalNode<'a> {
                    PascalNode::$variant(node)
                }
            }

            impl $node {
                /// Calls the visitor's method for this node.
                pub fn accept<R, C>(
                    &self,
                    visitor: &mut impl PascalVisitor<R, C>,
                    context: Option<&C>,
                ) -> R {
                    visitor.$visit(self, context)
                }
            }
        )*
    };
}

nodes! {
    Program(ProgramNode) => visit_program,
    Block(BlockNode) => visit_block,
    ConstantDefinition(ConstantDefinitionNode) => visit_constant_definition,
    TypeDefinition(TypeDefinitionNode) => visit_type_definition,
    VariableDeclaration(VariableDeclarationNode) => visit_variable_declaration,
    FormalParameter(FormalParameterNode) => visit_formal_parameter,
    Procedure(ProcedureNode) => visit_procedure,
    Function(FunctionNode) => visit_function,
    SimpleType(SimpleTypeNode) => visit_simple_type,
    SubrangeType(SubrangeTypeNode) => visit_subrange_type,
    EnumeratedType(EnumeratedTypeNode) => visit_enumerated_type,
    PointerType(PointerTypeNode) => visit_pointer_type,
    ArrayType(ArrayTypeNode) => visit_array_type,
    RecordType(RecordTypeNode) => visit_record_type,
    SetType(SetTypeNode) => visit_set_type,
    FileType(FileTypeNode) => visit_file_type,
    CompoundStatement(CompoundStatementNode) => visit_compound_statement,
    AssignmentStatement(AssignmentStatementNode) => visit_assignment_statement,
    ProcedureStatement(ProcedureStatementNode) => visit_procedure_statement,
    IfStatement(IfStatementNode) => visit_if_statement,
    CaseStatement(CaseStatementNode) => visit_case_statement,
    CaseElement(CaseElementNode) => visit_case_element,
    WhileStatement(WhileStatementNode) => visit_while_statement,
    RepeatStatement(RepeatStatementNode) => visit_repeat_statement,
    ForStatement(ForStatementNode) => visit_for_statement,
    WithStatement(WithStatementNode) => visit_with_statement,
    GotoStatement(GotoStatementNode) => visit_goto_statement,
    EmptyStatement(EmptyStatementNode) => visit_empty_statement,
    BinaryExpression(BinaryExpressionNode) => visit_binary_expression,
    UnaryExpression(UnaryExpressionNode) => visit_unary_expression,
    VariableExpression(VariableExpressionNode) => visit_variable_expression,
    ArrayAccessExpression(ArrayAccessExpressionNode) => visit_array_access_expression,
    FieldAccessExpression(FieldAccessExpressionNode) => visit_field_access_expression,
    PointerDereferenceExpression(PointerDereferenceExpressionNode) =>
        visit_pointer_dereference_expression,
    FunctionCallExpression(FunctionCallExpressionNode) => visit_function_call_expression,
    LiteralExpression(LiteralExpressionNode) => visit_literal_expression,
    SetExpression(SetExpressionNode) => visit_set_expression,
    SetElement(SetElementNode) => visit_set_element,
}

/// Collects children: each argument is a node, an `Option` of one or a slice of them.
macro_rules! children {
    ($($child:expr),* $(,)?) => {{
        let mut children: Vec<PascalNode<'_>> = Vec::new();
        $(Children::push_to($child, &mut children);)*
        children
    }};
}

/// What `children!` takes.
trait Children<'a> {
    fn push_to(self, children: &mut Vec<PascalNode<'a>>);
}

impl<'a, N> Children<'a> for &'a N
where
    PascalNode<'a>: From<&'a N>,
{
    fn push_to(self, children: &mut Vec<PascalNode<'a>>) {
        children.push(PascalNode::from(self));
    }
}

impl<'a, N> Children<'a> for &'a [N]
where
    PascalNode<'a>: From<&'a N>,
{
    fn push_to(self, children: &mut Vec<PascalNode<'a>>) {
        children.extend(self.iter().map(PascalNode::from));
    }
}

impl<'a, N> Children<'a> for Option<&'a N>
where
    PascalNode<'a>: From<&'a N>,
{
    fn push_to(self, children: &mut Vec<PascalNode<'a>>) {
        children.extend(self.map(PascalNode::from));
    }
}

/// A node with no children.
macro_rules! leaf {
    ($($node:ident),*) => {
        $(
            impl $node {
                /// The node's direct children: none.
                pub fn children(&self) -> Vec<PascalNode<'_>> {
                    Vec::new()
                }
            }
        )*
    };
}

leaf!(
    SimpleTypeNode,
    EnumeratedTypeNode,
    GotoStatementNode,
    EmptyStatementNode,
    VariableExpressionNode,
    LiteralExpressionNode
);

// ---------------------------------------------------------------------------
// Programs, blocks and declarations
// ---------------------------------------------------------------------------

/// A complete Pascal program.
#[derive(Clone, Debug, PartialEq)]
pub struct ProgramNode {
    pub name: String,
    pub parameters: Vec<String>,
    pub block: BlockNode,
}

impl ProgramNode {
    pub fn children(&self) -> Vec<PascalNode<'_>> {
        children!(&self.block)
    }
}

/// A Pascal block containing declarations and a compound statement.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BlockNode {
    pub labels: Vec<String>,
    pub constants: Vec<ConstantDefinitionNode>,
    pub types: Vec<TypeDefinitionNode>,
    pub variables: Vec<VariableDeclarationNode>,
    pub subroutines: Vec<SubroutineNode>,
    pub statement: CompoundStatementNode,
}

impl BlockNode {
    pub fn children(&self) -> Vec<PascalNode<'_>> {
        children!(
            &self.constants[..],
            &self.types[..],
            &self.variables[..],
            &self.subroutines[..],
            &self.statement,
        )
    }
}

node_enum!(
    /// A procedure or a function: the subroutines of a block, which Dart keeps as `PascalNode`s.
    SubroutineNode {
        Procedure(ProcedureNode),
        Function(FunctionNode),
    }
);

/// A constant definition: `name = value;`.
#[derive(Clone, Debug, PartialEq)]
pub struct ConstantDefinitionNode {
    pub name: String,
    pub value: ExpressionNode,
}

impl ConstantDefinitionNode {
    pub fn children(&self) -> Vec<PascalNode<'_>> {
        children!(&self.value)
    }
}

/// A type definition: `name = type;`.
#[derive(Clone, Debug, PartialEq)]
pub struct TypeDefinitionNode {
    pub name: String,
    pub r#type: TypeNode,
}

impl TypeDefinitionNode {
    pub fn children(&self) -> Vec<PascalNode<'_>> {
        children!(&self.r#type)
    }
}

/// A variable declaration: `var x, y: Integer;`.
#[derive(Clone, Debug, PartialEq)]
pub struct VariableDeclarationNode {
    pub names: Vec<String>,
    pub r#type: TypeNode,
}

impl VariableDeclarationNode {
    pub fn children(&self) -> Vec<PascalNode<'_>> {
        children!(&self.r#type)
    }
}

/// A formal parameter in a procedure or function heading.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FormalParameterNode {
    pub names: Vec<String>,
    pub r#type: Option<TypeNode>,
    pub is_var: bool,
    pub is_function: bool,
    pub is_procedure: bool,
}

impl FormalParameterNode {
    pub fn children(&self) -> Vec<PascalNode<'_>> {
        children!(self.r#type.as_ref())
    }
}

/// A procedure declaration.
#[derive(Clone, Debug, PartialEq)]
pub struct ProcedureNode {
    pub name: String,
    pub parameters: Vec<FormalParameterNode>,
    pub block: BlockNode,
}

impl ProcedureNode {
    pub fn children(&self) -> Vec<PascalNode<'_>> {
        children!(&self.parameters[..], &self.block)
    }
}

/// A function declaration.
#[derive(Clone, Debug, PartialEq)]
pub struct FunctionNode {
    pub name: String,
    pub parameters: Vec<FormalParameterNode>,
    pub return_type: TypeNode,
    pub block: BlockNode,
}

impl FunctionNode {
    pub fn children(&self) -> Vec<PascalNode<'_>> {
        children!(&self.parameters[..], &self.return_type, &self.block)
    }
}

// ---------------------------------------------------------------------------
// Types
// ---------------------------------------------------------------------------

node_enum!(
    /// A Pascal type.
    TypeNode {
        Simple(SimpleTypeNode),
        Subrange(SubrangeTypeNode),
        Enumerated(EnumeratedTypeNode),
        Pointer(PointerTypeNode),
        Array(ArrayTypeNode),
        Record(RecordTypeNode),
        Set(SetTypeNode),
        File(FileTypeNode),
    }
);

/// A simple named type, e.g. `Integer`, `Real`, `Boolean`.
#[derive(Clone, Debug, PartialEq)]
pub struct SimpleTypeNode {
    pub name: String,
}

/// A subrange type, e.g. `1..100` or `'a'..'z'`.
#[derive(Clone, Debug, PartialEq)]
pub struct SubrangeTypeNode {
    pub start: ExpressionNode,
    pub end: ExpressionNode,
}

impl SubrangeTypeNode {
    pub fn children(&self) -> Vec<PascalNode<'_>> {
        children!(&self.start, &self.end)
    }
}

/// An enumerated type, e.g. `(Red, Green, Blue)`.
#[derive(Clone, Debug, PartialEq)]
pub struct EnumeratedTypeNode {
    pub values: Vec<String>,
}

/// A pointer type, e.g. `^Integer` or `^Node`.
#[derive(Clone, Debug, PartialEq)]
pub struct PointerTypeNode {
    pub base_type: Box<TypeNode>,
}

impl PointerTypeNode {
    pub fn children(&self) -> Vec<PascalNode<'_>> {
        children!(&*self.base_type)
    }
}

/// An array type, e.g. `array [1..10] of Integer`.
#[derive(Clone, Debug, PartialEq)]
pub struct ArrayTypeNode {
    pub indices: Vec<TypeNode>,
    pub element_type: Box<TypeNode>,
}

impl ArrayTypeNode {
    pub fn children(&self) -> Vec<PascalNode<'_>> {
        children!(&self.indices[..], &*self.element_type)
    }
}

/// A record type, e.g. `record x, y: Real; end`.
#[derive(Clone, Debug, PartialEq)]
pub struct RecordTypeNode {
    pub fields: Vec<VariableDeclarationNode>,
}

impl RecordTypeNode {
    pub fn children(&self) -> Vec<PascalNode<'_>> {
        children!(&self.fields[..])
    }
}

/// A set type, e.g. `set of Char`.
#[derive(Clone, Debug, PartialEq)]
pub struct SetTypeNode {
    pub base_type: Box<TypeNode>,
}

impl SetTypeNode {
    pub fn children(&self) -> Vec<PascalNode<'_>> {
        children!(&*self.base_type)
    }
}

/// A file type, e.g. `file of Integer`.
#[derive(Clone, Debug, PartialEq)]
pub struct FileTypeNode {
    pub base_type: Option<Box<TypeNode>>,
}

impl FileTypeNode {
    pub fn children(&self) -> Vec<PascalNode<'_>> {
        children!(self.base_type.as_deref())
    }
}

// ---------------------------------------------------------------------------
// Statements
// ---------------------------------------------------------------------------

node_enum!(
    /// A Pascal statement.
    StatementNode {
        Compound(CompoundStatementNode),
        Assignment(AssignmentStatementNode),
        Procedure(ProcedureStatementNode),
        If(IfStatementNode),
        Case(CaseStatementNode),
        While(WhileStatementNode),
        Repeat(RepeatStatementNode),
        For(ForStatementNode),
        With(WithStatementNode),
        Goto(GotoStatementNode),
        Empty(EmptyStatementNode),
    }
);

/// Calls `$body` with `$statement` bound to whichever statement node `$self` holds.
macro_rules! each_statement {
    ($self:expr, |$statement:ident| $body:expr) => {
        match $self {
            StatementNode::Compound($statement) => $body,
            StatementNode::Assignment($statement) => $body,
            StatementNode::Procedure($statement) => $body,
            StatementNode::If($statement) => $body,
            StatementNode::Case($statement) => $body,
            StatementNode::While($statement) => $body,
            StatementNode::Repeat($statement) => $body,
            StatementNode::For($statement) => $body,
            StatementNode::With($statement) => $body,
            StatementNode::Goto($statement) => $body,
            StatementNode::Empty($statement) => $body,
        }
    };
}

impl StatementNode {
    /// The statement's label: Dart's `StatementNode.label`.
    pub fn label(&self) -> Option<&str> {
        each_statement!(self, |statement| statement.label.as_deref())
    }

    /// The same statement with `label`, as Dart's `statement` rule rebuilds it.
    pub fn with_label(mut self, label: String) -> StatementNode {
        each_statement!(&mut self, |statement| statement.label = Some(label));
        self
    }
}

impl Default for StatementNode {
    fn default() -> StatementNode {
        StatementNode::Empty(EmptyStatementNode::default())
    }
}

/// A compound statement: `begin s1; s2; end`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CompoundStatementNode {
    pub label: Option<String>,
    pub statements: Vec<StatementNode>,
}

impl CompoundStatementNode {
    pub fn children(&self) -> Vec<PascalNode<'_>> {
        children!(&self.statements[..])
    }
}

/// An assignment statement: `variable := expression`.
#[derive(Clone, Debug, PartialEq)]
pub struct AssignmentStatementNode {
    pub label: Option<String>,
    pub variable: ExpressionNode,
    pub value: ExpressionNode,
}

impl AssignmentStatementNode {
    pub fn children(&self) -> Vec<PascalNode<'_>> {
        children!(&self.variable, &self.value)
    }
}

/// A procedure statement / invocation: `WriteLn('hello')`.
#[derive(Clone, Debug, PartialEq)]
pub struct ProcedureStatementNode {
    pub label: Option<String>,
    pub name: String,
    pub arguments: Vec<ExpressionNode>,
}

impl ProcedureStatementNode {
    pub fn children(&self) -> Vec<PascalNode<'_>> {
        children!(&self.arguments[..])
    }
}

/// An `if` statement: `if condition then thenStatement [else elseStatement]`.
#[derive(Clone, Debug, PartialEq)]
pub struct IfStatementNode {
    pub label: Option<String>,
    pub condition: ExpressionNode,
    pub then_statement: Box<StatementNode>,
    pub else_statement: Option<Box<StatementNode>>,
}

impl IfStatementNode {
    pub fn children(&self) -> Vec<PascalNode<'_>> {
        children!(
            &self.condition,
            &*self.then_statement,
            self.else_statement.as_deref(),
        )
    }
}

/// A `case` statement: `case expr of const: stmt; ... end`.
#[derive(Clone, Debug, PartialEq)]
pub struct CaseStatementNode {
    pub label: Option<String>,
    pub expression: ExpressionNode,
    pub cases: Vec<CaseElementNode>,
}

impl CaseStatementNode {
    pub fn children(&self) -> Vec<PascalNode<'_>> {
        children!(&self.expression, &self.cases[..])
    }
}

/// A single element in a case statement: `const1, const2: stmt`.
#[derive(Clone, Debug, PartialEq)]
pub struct CaseElementNode {
    pub constants: Vec<ExpressionNode>,
    pub statement: StatementNode,
}

impl CaseElementNode {
    pub fn children(&self) -> Vec<PascalNode<'_>> {
        children!(&self.constants[..], &self.statement)
    }
}

/// A `while` loop: `while condition do statement`.
#[derive(Clone, Debug, PartialEq)]
pub struct WhileStatementNode {
    pub label: Option<String>,
    pub condition: ExpressionNode,
    pub statement: Box<StatementNode>,
}

impl WhileStatementNode {
    pub fn children(&self) -> Vec<PascalNode<'_>> {
        children!(&self.condition, &*self.statement)
    }
}

/// A `repeat` loop: `repeat s1; s2 until condition`.
#[derive(Clone, Debug, PartialEq)]
pub struct RepeatStatementNode {
    pub label: Option<String>,
    pub statements: Vec<StatementNode>,
    pub condition: ExpressionNode,
}

impl RepeatStatementNode {
    pub fn children(&self) -> Vec<PascalNode<'_>> {
        children!(&self.statements[..], &self.condition)
    }
}

/// A `for` loop: `for variable := initial to/downto final do statement`.
#[derive(Clone, Debug, PartialEq)]
pub struct ForStatementNode {
    pub label: Option<String>,
    pub variable: String,
    pub initial_value: ExpressionNode,
    pub is_down_to: bool,
    pub final_value: ExpressionNode,
    pub statement: Box<StatementNode>,
}

impl ForStatementNode {
    pub fn children(&self) -> Vec<PascalNode<'_>> {
        children!(&self.initial_value, &self.final_value, &*self.statement)
    }
}

/// A `with` statement: `with r1, r2 do statement`.
#[derive(Clone, Debug, PartialEq)]
pub struct WithStatementNode {
    pub label: Option<String>,
    pub records: Vec<ExpressionNode>,
    pub statement: Box<StatementNode>,
}

impl WithStatementNode {
    pub fn children(&self) -> Vec<PascalNode<'_>> {
        children!(&self.records[..], &*self.statement)
    }
}

/// A `goto` statement: `goto label`.
#[derive(Clone, Debug, PartialEq)]
pub struct GotoStatementNode {
    pub label: Option<String>,
    pub target_label: String,
}

/// An empty statement.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EmptyStatementNode {
    pub label: Option<String>,
}

// ---------------------------------------------------------------------------
// Expressions
// ---------------------------------------------------------------------------

node_enum!(
    /// A Pascal expression.
    ExpressionNode {
        Binary(BinaryExpressionNode),
        Unary(UnaryExpressionNode),
        Variable(VariableExpressionNode),
        ArrayAccess(ArrayAccessExpressionNode),
        FieldAccess(FieldAccessExpressionNode),
        PointerDereference(PointerDereferenceExpressionNode),
        FunctionCall(FunctionCallExpressionNode),
        Literal(LiteralExpressionNode),
        Set(SetExpressionNode),
    }
);

/// A binary expression: `left operator right`.
#[derive(Clone, Debug, PartialEq)]
pub struct BinaryExpressionNode {
    pub operator: String,
    pub left: Box<ExpressionNode>,
    pub right: Box<ExpressionNode>,
}

impl BinaryExpressionNode {
    pub fn children(&self) -> Vec<PascalNode<'_>> {
        children!(&*self.left, &*self.right)
    }
}

/// A unary expression: `+x`, `-x`, `not b`.
#[derive(Clone, Debug, PartialEq)]
pub struct UnaryExpressionNode {
    pub operator: String,
    pub operand: Box<ExpressionNode>,
}

impl UnaryExpressionNode {
    pub fn children(&self) -> Vec<PascalNode<'_>> {
        children!(&*self.operand)
    }
}

/// A simple variable identifier: `x`.
#[derive(Clone, Debug, PartialEq)]
pub struct VariableExpressionNode {
    pub name: String,
}

/// An array element access: `arr[i, j]`.
#[derive(Clone, Debug, PartialEq)]
pub struct ArrayAccessExpressionNode {
    pub array: Box<ExpressionNode>,
    pub indices: Vec<ExpressionNode>,
}

impl ArrayAccessExpressionNode {
    pub fn children(&self) -> Vec<PascalNode<'_>> {
        children!(&*self.array, &self.indices[..])
    }
}

/// A record field access: `rec.field`.
#[derive(Clone, Debug, PartialEq)]
pub struct FieldAccessExpressionNode {
    pub record: Box<ExpressionNode>,
    pub field: String,
}

impl FieldAccessExpressionNode {
    pub fn children(&self) -> Vec<PascalNode<'_>> {
        children!(&*self.record)
    }
}

/// A pointer dereference: `ptr^`.
#[derive(Clone, Debug, PartialEq)]
pub struct PointerDereferenceExpressionNode {
    pub pointer: Box<ExpressionNode>,
}

impl PointerDereferenceExpressionNode {
    pub fn children(&self) -> Vec<PascalNode<'_>> {
        children!(&*self.pointer)
    }
}

/// A function invocation: `Sin(x)` or `Func(a, b)`.
#[derive(Clone, Debug, PartialEq)]
pub struct FunctionCallExpressionNode {
    pub name: String,
    pub arguments: Vec<ExpressionNode>,
}

impl FunctionCallExpressionNode {
    pub fn children(&self) -> Vec<PascalNode<'_>> {
        children!(&self.arguments[..])
    }
}

/// A literal value (number, string, char, nil, boolean).
#[derive(Clone, Debug, PartialEq)]
pub struct LiteralExpressionNode {
    pub raw: String,
    pub value: LiteralValue,
}

/// A set literal: `[1, 2..5, 8]`.
#[derive(Clone, Debug, PartialEq)]
pub struct SetExpressionNode {
    pub elements: Vec<SetElementNode>,
}

impl SetExpressionNode {
    pub fn children(&self) -> Vec<PascalNode<'_>> {
        children!(&self.elements[..])
    }
}

/// A single element or range in a set literal: `e` or `e1..e2`.
#[derive(Clone, Debug, PartialEq)]
pub struct SetElementNode {
    pub start: ExpressionNode,
    pub end: Option<ExpressionNode>,
}

impl SetElementNode {
    pub fn children(&self) -> Vec<PascalNode<'_>> {
        children!(&self.start, self.end.as_ref())
    }
}

//! Dart's `test/pascal/ast_test.dart`: each node's `accept` and `children`.

use googletest::prelude::*;

use super::ast::*;

/// Dart's `TestPascalVisitor`: returns the node's name, a detail or two, and the context.
struct TestPascalVisitor;

/// The context as Dart writes it.
fn ctx(context: Option<&String>) -> &str {
    context.map_or("null", String::as_str)
}

impl PascalVisitor<String, String> for TestPascalVisitor {
    fn visit_program(&mut self, node: &ProgramNode, context: Option<&String>) -> String {
        format!("ProgramNode:{}:{}", node.name, ctx(context))
    }

    fn visit_block(&mut self, _node: &BlockNode, context: Option<&String>) -> String {
        format!("BlockNode:{}", ctx(context))
    }

    fn visit_constant_definition(
        &mut self,
        node: &ConstantDefinitionNode,
        context: Option<&String>,
    ) -> String {
        format!("ConstantDefinitionNode:{}:{}", node.name, ctx(context))
    }

    fn visit_type_definition(
        &mut self,
        node: &TypeDefinitionNode,
        context: Option<&String>,
    ) -> String {
        format!("TypeDefinitionNode:{}:{}", node.name, ctx(context))
    }

    fn visit_variable_declaration(
        &mut self,
        node: &VariableDeclarationNode,
        context: Option<&String>,
    ) -> String {
        format!(
            "VariableDeclarationNode:{}:{}",
            node.names.join(","),
            ctx(context)
        )
    }

    fn visit_formal_parameter(
        &mut self,
        node: &FormalParameterNode,
        context: Option<&String>,
    ) -> String {
        format!(
            "FormalParameterNode:{}:{}",
            node.names.join(","),
            ctx(context)
        )
    }

    fn visit_procedure(&mut self, node: &ProcedureNode, context: Option<&String>) -> String {
        format!("ProcedureNode:{}:{}", node.name, ctx(context))
    }

    fn visit_function(&mut self, node: &FunctionNode, context: Option<&String>) -> String {
        format!("FunctionNode:{}:{}", node.name, ctx(context))
    }

    fn visit_simple_type(&mut self, node: &SimpleTypeNode, context: Option<&String>) -> String {
        format!("SimpleTypeNode:{}:{}", node.name, ctx(context))
    }

    fn visit_subrange_type(
        &mut self,
        _node: &SubrangeTypeNode,
        context: Option<&String>,
    ) -> String {
        format!("SubrangeTypeNode:{}", ctx(context))
    }

    fn visit_enumerated_type(
        &mut self,
        node: &EnumeratedTypeNode,
        context: Option<&String>,
    ) -> String {
        format!(
            "EnumeratedTypeNode:{}:{}",
            node.values.join(","),
            ctx(context)
        )
    }

    fn visit_pointer_type(&mut self, _node: &PointerTypeNode, context: Option<&String>) -> String {
        format!("PointerTypeNode:{}", ctx(context))
    }

    fn visit_array_type(&mut self, _node: &ArrayTypeNode, context: Option<&String>) -> String {
        format!("ArrayTypeNode:{}", ctx(context))
    }

    fn visit_record_type(&mut self, _node: &RecordTypeNode, context: Option<&String>) -> String {
        format!("RecordTypeNode:{}", ctx(context))
    }

    fn visit_set_type(&mut self, _node: &SetTypeNode, context: Option<&String>) -> String {
        format!("SetTypeNode:{}", ctx(context))
    }

    fn visit_file_type(&mut self, _node: &FileTypeNode, context: Option<&String>) -> String {
        format!("FileTypeNode:{}", ctx(context))
    }

    fn visit_compound_statement(
        &mut self,
        _node: &CompoundStatementNode,
        context: Option<&String>,
    ) -> String {
        format!("CompoundStatementNode:{}", ctx(context))
    }

    fn visit_assignment_statement(
        &mut self,
        _node: &AssignmentStatementNode,
        context: Option<&String>,
    ) -> String {
        format!("AssignmentStatementNode:{}", ctx(context))
    }

    fn visit_procedure_statement(
        &mut self,
        node: &ProcedureStatementNode,
        context: Option<&String>,
    ) -> String {
        format!("ProcedureStatementNode:{}:{}", node.name, ctx(context))
    }

    fn visit_if_statement(&mut self, _node: &IfStatementNode, context: Option<&String>) -> String {
        format!("IfStatementNode:{}", ctx(context))
    }

    fn visit_case_statement(
        &mut self,
        _node: &CaseStatementNode,
        context: Option<&String>,
    ) -> String {
        format!("CaseStatementNode:{}", ctx(context))
    }

    fn visit_case_element(&mut self, _node: &CaseElementNode, context: Option<&String>) -> String {
        format!("CaseElementNode:{}", ctx(context))
    }

    fn visit_while_statement(
        &mut self,
        _node: &WhileStatementNode,
        context: Option<&String>,
    ) -> String {
        format!("WhileStatementNode:{}", ctx(context))
    }

    fn visit_repeat_statement(
        &mut self,
        _node: &RepeatStatementNode,
        context: Option<&String>,
    ) -> String {
        format!("RepeatStatementNode:{}", ctx(context))
    }

    fn visit_for_statement(&mut self, node: &ForStatementNode, context: Option<&String>) -> String {
        format!(
            "ForStatementNode:{}:{}:{}",
            node.variable,
            node.is_down_to,
            ctx(context)
        )
    }

    fn visit_with_statement(
        &mut self,
        _node: &WithStatementNode,
        context: Option<&String>,
    ) -> String {
        format!("WithStatementNode:{}", ctx(context))
    }

    fn visit_goto_statement(
        &mut self,
        node: &GotoStatementNode,
        context: Option<&String>,
    ) -> String {
        format!("GotoStatementNode:{}:{}", node.target_label, ctx(context))
    }

    fn visit_empty_statement(
        &mut self,
        _node: &EmptyStatementNode,
        context: Option<&String>,
    ) -> String {
        format!("EmptyStatementNode:{}", ctx(context))
    }

    fn visit_binary_expression(
        &mut self,
        node: &BinaryExpressionNode,
        context: Option<&String>,
    ) -> String {
        format!("BinaryExpressionNode:{}:{}", node.operator, ctx(context))
    }

    fn visit_unary_expression(
        &mut self,
        node: &UnaryExpressionNode,
        context: Option<&String>,
    ) -> String {
        format!("UnaryExpressionNode:{}:{}", node.operator, ctx(context))
    }

    fn visit_variable_expression(
        &mut self,
        node: &VariableExpressionNode,
        context: Option<&String>,
    ) -> String {
        format!("VariableExpressionNode:{}:{}", node.name, ctx(context))
    }

    fn visit_array_access_expression(
        &mut self,
        _node: &ArrayAccessExpressionNode,
        context: Option<&String>,
    ) -> String {
        format!("ArrayAccessExpressionNode:{}", ctx(context))
    }

    fn visit_field_access_expression(
        &mut self,
        node: &FieldAccessExpressionNode,
        context: Option<&String>,
    ) -> String {
        format!("FieldAccessExpressionNode:{}:{}", node.field, ctx(context))
    }

    fn visit_pointer_dereference_expression(
        &mut self,
        _node: &PointerDereferenceExpressionNode,
        context: Option<&String>,
    ) -> String {
        format!("PointerDereferenceExpressionNode:{}", ctx(context))
    }

    fn visit_function_call_expression(
        &mut self,
        node: &FunctionCallExpressionNode,
        context: Option<&String>,
    ) -> String {
        format!("FunctionCallExpressionNode:{}:{}", node.name, ctx(context))
    }

    fn visit_literal_expression(
        &mut self,
        node: &LiteralExpressionNode,
        context: Option<&String>,
    ) -> String {
        format!("LiteralExpressionNode:{}:{}", node.value, ctx(context))
    }

    fn visit_set_expression(
        &mut self,
        _node: &SetExpressionNode,
        context: Option<&String>,
    ) -> String {
        format!("SetExpressionNode:{}", ctx(context))
    }

    fn visit_set_element(&mut self, _node: &SetElementNode, context: Option<&String>) -> String {
        format!("SetElementNode:{}", ctx(context))
    }
}

/// Dart's context, `'test'`.
fn context() -> Option<String> {
    Some("test".to_string())
}

/// `node`'s children.
fn children<'a>(node: impl Into<PascalNode<'a>>) -> Vec<PascalNode<'a>> {
    node.into().children()
}

fn literal(raw: &str, value: LiteralValue) -> ExpressionNode {
    ExpressionNode::Literal(LiteralExpressionNode {
        raw: raw.to_string(),
        value,
    })
}

fn int_literal(n: i64) -> ExpressionNode {
    literal(&n.to_string(), LiteralValue::Int(n))
}

fn simple(name: &str) -> TypeNode {
    TypeNode::Simple(SimpleTypeNode {
        name: name.to_string(),
    })
}

fn names(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| name.to_string()).collect()
}

fn empty() -> StatementNode {
    StatementNode::Empty(EmptyStatementNode::default())
}

fn variable(name: &str) -> ExpressionNode {
    ExpressionNode::Variable(VariableExpressionNode {
        name: name.to_string(),
    })
}

// program and block nodes

#[gtest]
fn program_node_and_block_node() {
    let block = BlockNode {
        labels: names(&["10", "20"]),
        statement: CompoundStatementNode {
            label: None,
            statements: vec![empty()],
        },
        ..BlockNode::default()
    };
    let program = ProgramNode {
        name: "MyProg".to_string(),
        parameters: names(&["input", "output"]),
        block: block.clone(),
    };

    expect_that!(
        program.accept(&mut TestPascalVisitor, context().as_ref()),
        eq("ProgramNode:MyProg:test")
    );
    expect_that!(
        children(&program),
        elements_are![eq(&PascalNode::from(&block))]
    );
    expect_that!(program.parameters, elements_are![eq("input"), eq("output")]);

    expect_that!(
        block.accept(&mut TestPascalVisitor, context().as_ref()),
        eq("BlockNode:test")
    );
    expect_that!(block.labels, elements_are![eq("10"), eq("20")]);
    expect_true!(
        children(&block)
            .iter()
            .any(|child| matches!(child, PascalNode::CompoundStatement(_)))
    );
}

// declaration and subroutine nodes

#[gtest]
fn constant_definition_node() {
    let lit = int_literal(42);
    let definition = ConstantDefinitionNode {
        name: "MAX".to_string(),
        value: lit.clone(),
    };
    expect_that!(
        definition.accept(&mut TestPascalVisitor, context().as_ref()),
        eq("ConstantDefinitionNode:MAX:test")
    );
    expect_that!(
        children(&definition),
        elements_are![eq(&PascalNode::from(&lit))]
    );
}

#[gtest]
fn type_definition_node() {
    let integer = simple("integer");
    let definition = TypeDefinitionNode {
        name: "TInt".to_string(),
        r#type: integer.clone(),
    };
    expect_that!(
        definition.accept(&mut TestPascalVisitor, context().as_ref()),
        eq("TypeDefinitionNode:TInt:test")
    );
    expect_that!(
        children(&definition),
        elements_are![eq(&PascalNode::from(&integer))]
    );
}

#[gtest]
fn variable_declaration_node() {
    let integer = simple("integer");
    let declaration = VariableDeclarationNode {
        names: names(&["x", "y"]),
        r#type: integer.clone(),
    };
    expect_that!(
        declaration.accept(&mut TestPascalVisitor, context().as_ref()),
        eq("VariableDeclarationNode:x,y:test")
    );
    expect_that!(
        children(&declaration),
        elements_are![eq(&PascalNode::from(&integer))]
    );
}

#[gtest]
fn formal_parameter_node() {
    let integer = simple("integer");
    let parameter = FormalParameterNode {
        is_var: true,
        names: names(&["a", "b"]),
        r#type: Some(integer.clone()),
        ..FormalParameterNode::default()
    };
    expect_that!(
        parameter.accept(&mut TestPascalVisitor, context().as_ref()),
        eq("FormalParameterNode:a,b:test")
    );
    expect_that!(
        children(&parameter),
        elements_are![eq(&PascalNode::from(&integer))]
    );
    expect_true!(parameter.is_var);
    expect_that!(parameter.r#type, some(eq(&integer)));
}

#[gtest]
fn procedure_node_and_function_node() {
    let parameter = FormalParameterNode {
        names: names(&["p"]),
        r#type: Some(simple("real")),
        ..FormalParameterNode::default()
    };
    let block = BlockNode::default();

    let procedure = ProcedureNode {
        name: "DoWork".to_string(),
        parameters: vec![parameter.clone()],
        block: block.clone(),
    };
    expect_that!(
        procedure.accept(&mut TestPascalVisitor, context().as_ref()),
        eq("ProcedureNode:DoWork:test")
    );
    expect_that!(
        children(&procedure),
        elements_are![
            eq(&PascalNode::from(&parameter)),
            eq(&PascalNode::from(&block))
        ]
    );

    let function = FunctionNode {
        name: "GetVal".to_string(),
        parameters: vec![parameter.clone()],
        return_type: simple("real"),
        block: block.clone(),
    };
    expect_that!(
        function.accept(&mut TestPascalVisitor, context().as_ref()),
        eq("FunctionNode:GetVal:test")
    );
    let real = simple("real");
    expect_that!(
        children(&function),
        elements_are![
            eq(&PascalNode::from(&parameter)),
            eq(&PascalNode::from(&real)),
            eq(&PascalNode::from(&block))
        ]
    );
    expect_that!(function.return_type, eq(&real));
}

// type nodes

#[gtest]
fn simple_type_node_and_subrange_type_node() {
    let char_type = SimpleTypeNode {
        name: "char".to_string(),
    };
    expect_that!(
        char_type.accept(&mut TestPascalVisitor, context().as_ref()),
        eq("SimpleTypeNode:char:test")
    );
    expect_that!(children(&char_type), is_empty());

    let (one, ten) = (int_literal(1), int_literal(10));
    let subrange = SubrangeTypeNode {
        start: one.clone(),
        end: ten.clone(),
    };
    expect_that!(
        subrange.accept(&mut TestPascalVisitor, context().as_ref()),
        eq("SubrangeTypeNode:test")
    );
    expect_that!(
        children(&subrange),
        elements_are![eq(&PascalNode::from(&one)), eq(&PascalNode::from(&ten))]
    );
}

#[gtest]
fn enumerated_type_node_and_pointer_type_node() {
    let enumerated = EnumeratedTypeNode {
        values: names(&["red", "green", "blue"]),
    };
    expect_that!(
        enumerated.accept(&mut TestPascalVisitor, context().as_ref()),
        eq("EnumeratedTypeNode:red,green,blue:test")
    );
    expect_that!(children(&enumerated), is_empty());

    let node = simple("node");
    let pointer = PointerTypeNode {
        base_type: Box::new(node.clone()),
    };
    expect_that!(
        pointer.accept(&mut TestPascalVisitor, context().as_ref()),
        eq("PointerTypeNode:test")
    );
    expect_that!(
        children(&pointer),
        elements_are![eq(&PascalNode::from(&node))]
    );
}

#[gtest]
fn array_type_node_and_record_type_node() {
    let char_type = simple("char");
    let subrange = TypeNode::Subrange(SubrangeTypeNode {
        start: int_literal(1),
        end: int_literal(10),
    });
    let array = ArrayTypeNode {
        indices: vec![subrange.clone()],
        element_type: Box::new(char_type.clone()),
    };
    expect_that!(
        array.accept(&mut TestPascalVisitor, context().as_ref()),
        eq("ArrayTypeNode:test")
    );
    expect_that!(
        children(&array),
        elements_are![
            eq(&PascalNode::from(&subrange)),
            eq(&PascalNode::from(&char_type))
        ]
    );

    let field = VariableDeclarationNode {
        names: names(&["name"]),
        r#type: char_type,
    };
    let record = RecordTypeNode {
        fields: vec![field.clone()],
    };
    expect_that!(
        record.accept(&mut TestPascalVisitor, context().as_ref()),
        eq("RecordTypeNode:test")
    );
    expect_that!(
        children(&record),
        elements_are![eq(&PascalNode::from(&field))]
    );
}

#[gtest]
fn set_type_node_and_file_type_node() {
    let char_type = simple("char");
    let set = SetTypeNode {
        base_type: Box::new(char_type.clone()),
    };
    expect_that!(
        set.accept(&mut TestPascalVisitor, context().as_ref()),
        eq("SetTypeNode:test")
    );
    expect_that!(
        children(&set),
        elements_are![eq(&PascalNode::from(&char_type))]
    );

    let file = FileTypeNode {
        base_type: Some(Box::new(char_type.clone())),
    };
    expect_that!(
        file.accept(&mut TestPascalVisitor, context().as_ref()),
        eq("FileTypeNode:test")
    );
    expect_that!(
        children(&file),
        elements_are![eq(&PascalNode::from(&char_type))]
    );
}

// statement nodes

fn true_literal() -> ExpressionNode {
    literal("true", LiteralValue::Bool(true))
}

#[gtest]
fn compound_statement_node_and_empty_statement_node() {
    let empty_node = EmptyStatementNode::default();
    expect_that!(
        empty_node.accept(&mut TestPascalVisitor, context().as_ref()),
        eq("EmptyStatementNode:test")
    );
    expect_that!(children(&empty_node), is_empty());

    let empty = empty();

    let compound = CompoundStatementNode {
        label: None,
        statements: vec![empty.clone(), empty.clone()],
    };
    expect_that!(
        compound.accept(&mut TestPascalVisitor, context().as_ref()),
        eq("CompoundStatementNode:test")
    );
    expect_that!(
        children(&compound),
        elements_are![eq(&PascalNode::from(&empty)), eq(&PascalNode::from(&empty))]
    );
}

#[gtest]
fn assignment_statement_node_and_procedure_statement_node() {
    let assign = AssignmentStatementNode {
        label: None,
        variable: variable("x"),
        value: int_literal(10),
    };
    expect_that!(
        assign.accept(&mut TestPascalVisitor, context().as_ref()),
        eq("AssignmentStatementNode:test")
    );
    expect_that!(children(&assign), len(eq(2)));

    let call = ProcedureStatementNode {
        label: None,
        name: "WriteLn".to_string(),
        arguments: vec![literal("'hello'", LiteralValue::Str("hello".to_string()))],
    };
    expect_that!(
        call.accept(&mut TestPascalVisitor, context().as_ref()),
        eq("ProcedureStatementNode:WriteLn:test")
    );
    expect_that!(children(&call), len(eq(1)));
}

#[gtest]
fn if_statement_node_with_and_without_else() {
    let (condition, empty) = (true_literal(), empty());
    let if_else = IfStatementNode {
        label: None,
        condition: condition.clone(),
        then_statement: Box::new(empty.clone()),
        else_statement: Some(Box::new(empty.clone())),
    };
    expect_that!(
        if_else.accept(&mut TestPascalVisitor, context().as_ref()),
        eq("IfStatementNode:test")
    );
    expect_that!(
        children(&if_else),
        elements_are![
            eq(&PascalNode::from(&condition)),
            eq(&PascalNode::from(&empty)),
            eq(&PascalNode::from(&empty))
        ]
    );

    let if_only = IfStatementNode {
        else_statement: None,
        ..if_else
    };
    expect_that!(
        children(&if_only),
        elements_are![
            eq(&PascalNode::from(&condition)),
            eq(&PascalNode::from(&empty))
        ]
    );
}

#[gtest]
fn case_statement_node_and_case_element_node() {
    let element = CaseElementNode {
        constants: vec![int_literal(1)],
        statement: empty(),
    };
    expect_that!(
        element.accept(&mut TestPascalVisitor, context().as_ref()),
        eq("CaseElementNode:test")
    );
    expect_that!(children(&element), len(eq(2)));

    let x = variable("x");
    let case = CaseStatementNode {
        label: None,
        expression: x.clone(),
        cases: vec![element.clone()],
    };
    expect_that!(
        case.accept(&mut TestPascalVisitor, context().as_ref()),
        eq("CaseStatementNode:test")
    );
    expect_that!(
        children(&case),
        elements_are![eq(&PascalNode::from(&x)), eq(&PascalNode::from(&element))]
    );
}

#[gtest]
fn while_statement_node_and_repeat_statement_node() {
    let (condition, empty) = (true_literal(), empty());
    let while_statement = WhileStatementNode {
        label: None,
        condition: condition.clone(),
        statement: Box::new(empty.clone()),
    };
    expect_that!(
        while_statement.accept(&mut TestPascalVisitor, context().as_ref()),
        eq("WhileStatementNode:test")
    );
    expect_that!(
        children(&while_statement),
        elements_are![
            eq(&PascalNode::from(&condition)),
            eq(&PascalNode::from(&empty))
        ]
    );

    let repeat_statement = RepeatStatementNode {
        label: None,
        statements: vec![empty.clone()],
        condition: condition.clone(),
    };
    expect_that!(
        repeat_statement.accept(&mut TestPascalVisitor, context().as_ref()),
        eq("RepeatStatementNode:test")
    );
    expect_that!(
        children(&repeat_statement),
        elements_are![
            eq(&PascalNode::from(&empty)),
            eq(&PascalNode::from(&condition))
        ]
    );
}

#[gtest]
fn for_statement_node_to_and_downto() {
    let up = ForStatementNode {
        label: None,
        variable: "i".to_string(),
        initial_value: int_literal(1),
        is_down_to: false,
        final_value: int_literal(10),
        statement: Box::new(empty()),
    };
    expect_that!(
        up.accept(&mut TestPascalVisitor, context().as_ref()),
        eq("ForStatementNode:i:false:test")
    );
    expect_that!(children(&up), len(eq(3)));

    let down = ForStatementNode {
        label: None,
        variable: "j".to_string(),
        initial_value: int_literal(10),
        is_down_to: true,
        final_value: int_literal(1),
        statement: Box::new(empty()),
    };
    expect_that!(
        down.accept(&mut TestPascalVisitor, context().as_ref()),
        eq("ForStatementNode:j:true:test")
    );
}

#[gtest]
fn with_statement_node_and_goto_statement_node() {
    let (x, empty) = (variable("x"), empty());
    let with = WithStatementNode {
        label: None,
        records: vec![x.clone()],
        statement: Box::new(empty.clone()),
    };
    expect_that!(
        with.accept(&mut TestPascalVisitor, context().as_ref()),
        eq("WithStatementNode:test")
    );
    expect_that!(
        children(&with),
        elements_are![eq(&PascalNode::from(&x)), eq(&PascalNode::from(&empty))]
    );

    let goto = GotoStatementNode {
        label: None,
        target_label: "100".to_string(),
    };
    expect_that!(
        goto.accept(&mut TestPascalVisitor, context().as_ref()),
        eq("GotoStatementNode:100:test")
    );
    expect_that!(children(&goto), is_empty());
}

// expression nodes

#[gtest]
fn binary_expression_node_and_unary_expression_node() {
    let (left, right) = (int_literal(5), int_literal(3));
    let binary = BinaryExpressionNode {
        operator: "+".to_string(),
        left: Box::new(left.clone()),
        right: Box::new(right.clone()),
    };
    expect_that!(
        binary.accept(&mut TestPascalVisitor, context().as_ref()),
        eq("BinaryExpressionNode:+:test")
    );
    expect_that!(
        children(&binary),
        elements_are![eq(&PascalNode::from(&left)), eq(&PascalNode::from(&right))]
    );

    let unary = UnaryExpressionNode {
        operator: "-".to_string(),
        operand: Box::new(left.clone()),
    };
    expect_that!(
        unary.accept(&mut TestPascalVisitor, context().as_ref()),
        eq("UnaryExpressionNode:-:test")
    );
    expect_that!(
        children(&unary),
        elements_are![eq(&PascalNode::from(&left))]
    );
}

#[gtest]
fn variable_expression_node_and_literal_expression_node() {
    let arr = VariableExpressionNode {
        name: "arr".to_string(),
    };
    expect_that!(
        arr.accept(&mut TestPascalVisitor, context().as_ref()),
        eq("VariableExpressionNode:arr:test")
    );
    expect_that!(children(&arr), is_empty());

    let lit = LiteralExpressionNode {
        raw: "'val'".to_string(),
        value: LiteralValue::Str("val".to_string()),
    };
    expect_that!(
        lit.accept(&mut TestPascalVisitor, context().as_ref()),
        eq("LiteralExpressionNode:val:test")
    );
    expect_that!(children(&lit), is_empty());
}

#[gtest]
fn array_access_expression_node_and_field_access_expression_node() {
    let (arr, five) = (variable("arr"), int_literal(5));
    let access = ArrayAccessExpressionNode {
        array: Box::new(arr.clone()),
        indices: vec![five.clone()],
    };
    expect_that!(
        access.accept(&mut TestPascalVisitor, context().as_ref()),
        eq("ArrayAccessExpressionNode:test")
    );
    expect_that!(
        children(&access),
        elements_are![eq(&PascalNode::from(&arr)), eq(&PascalNode::from(&five))]
    );

    let field = FieldAccessExpressionNode {
        record: Box::new(arr.clone()),
        field: "count".to_string(),
    };
    expect_that!(
        field.accept(&mut TestPascalVisitor, context().as_ref()),
        eq("FieldAccessExpressionNode:count:test")
    );
    expect_that!(children(&field), elements_are![eq(&PascalNode::from(&arr))]);
}

#[gtest]
fn pointer_dereference_expression_node_and_function_call_expression_node() {
    let (arr, five) = (variable("arr"), int_literal(5));
    let dereference = PointerDereferenceExpressionNode {
        pointer: Box::new(arr.clone()),
    };
    expect_that!(
        dereference.accept(&mut TestPascalVisitor, context().as_ref()),
        eq("PointerDereferenceExpressionNode:test")
    );
    expect_that!(
        children(&dereference),
        elements_are![eq(&PascalNode::from(&arr))]
    );

    let call = FunctionCallExpressionNode {
        name: "Sqrt".to_string(),
        arguments: vec![five.clone()],
    };
    expect_that!(
        call.accept(&mut TestPascalVisitor, context().as_ref()),
        eq("FunctionCallExpressionNode:Sqrt:test")
    );
    expect_that!(children(&call), elements_are![eq(&PascalNode::from(&five))]);
}

#[gtest]
fn set_expression_node_and_set_element_node() {
    let (left, right) = (int_literal(5), int_literal(3));
    let single = SetElementNode {
        start: left.clone(),
        end: None,
    };
    let range = SetElementNode {
        start: left.clone(),
        end: Some(right.clone()),
    };

    expect_that!(
        single.accept(&mut TestPascalVisitor, context().as_ref()),
        eq("SetElementNode:test")
    );
    expect_that!(
        children(&single),
        elements_are![eq(&PascalNode::from(&left))]
    );

    expect_that!(
        range.accept(&mut TestPascalVisitor, context().as_ref()),
        eq("SetElementNode:test")
    );
    expect_that!(
        children(&range),
        elements_are![eq(&PascalNode::from(&left)), eq(&PascalNode::from(&right))]
    );

    let set = SetExpressionNode {
        elements: vec![single.clone(), range.clone()],
    };
    expect_that!(
        set.accept(&mut TestPascalVisitor, context().as_ref()),
        eq("SetExpressionNode:test")
    );
    expect_that!(
        children(&set),
        elements_are![
            eq(&PascalNode::from(&single)),
            eq(&PascalNode::from(&range))
        ]
    );
}

/// Not in Dart's tests: walking a parsed program through `children`, visiting each node with no
/// context.
#[gtest]
fn visitor_walks_a_parsed_program() {
    use super::parser::PascalParserDefinition;
    use rust_petitparser::prelude::*;

    /// What the visitor says for `node` and each node below it, depth first.
    fn walk(node: PascalNode<'_>, visits: &mut Vec<String>) {
        visits.push(node.accept(&mut TestPascalVisitor, None));
        for child in node.children() {
            walk(child, visits);
        }
    }

    let program = PascalParserDefinition::new()
        .parse("program p; var x: Integer; begin x := 1 + 2 end.")
        .unwrap()
        .value;
    let mut visits = Vec::new();
    walk(PascalNode::from(&program), &mut visits);
    // Dart builds `1 + 2` as `1 + (+2)`.
    expect_that!(
        visits,
        elements_are![
            eq("ProgramNode:p:null"),
            eq("BlockNode:null"),
            eq("VariableDeclarationNode:x:null"),
            eq("SimpleTypeNode:Integer:null"),
            eq("CompoundStatementNode:null"),
            eq("AssignmentStatementNode:null"),
            eq("VariableExpressionNode:x:null"),
            eq("BinaryExpressionNode:+:null"),
            eq("LiteralExpressionNode:1:null"),
            eq("UnaryExpressionNode:+:null"),
            eq("LiteralExpressionNode:2:null"),
        ]
    );
}

//! Dart's `test/dart/ast_test.dart`: the trees `parse_dart` builds, and nodes built by hand with
//! their `Display` (Dart's `toString`).

use googletest::prelude::*;

use super::ast::*;
use super::parser::parse_dart;

fn id(name: &str) -> ExpressionNode {
    IdentifierNode {
        name: name.to_string(),
    }
    .into()
}

fn int(value: i64) -> ExpressionNode {
    IntegerLiteralNode { value }.into()
}

fn boolean(value: bool) -> ExpressionNode {
    BooleanLiteralNode { value }.into()
}

fn text(value: &str) -> ExpressionNode {
    StringLiteralNode {
        value: value.to_string(),
        is_raw: false,
    }
    .into()
}

fn named(name: &str) -> TypeNode {
    NamedTypeNode {
        name: name.to_string(),
        ..NamedTypeNode::default()
    }
    .into()
}

fn empty() -> Box<StatementNode> {
    Box::new(EmptyStatementNode.into())
}

fn constant(value: i64) -> PatternNode {
    ConstantPatternNode {
        expression: Box::new(int(value)),
    }
    .into()
}

fn variable(name: &str) -> PatternNode {
    VariablePatternNode {
        name: name.to_string(),
        ..VariablePatternNode::default()
    }
    .into()
}

#[gtest]
fn parse_dart_produces_compilation_unit_node() {
    let unit = parse_dart(
        r#"
library sample;

import "dart:math";

class Point {
  const Point(this.x, this.y);
  final double x;
  final double y;
}

void main() {
  const p = Point(1.0, 2.0);
  print(p);
}
"#,
    )
    .unwrap();
    expect_that!(unit.directives, len(eq(2)));
    expect_true!(matches!(unit.directives[0], DirectiveNode::Library(_)));
    expect_true!(matches!(unit.directives[1], DirectiveNode::Import(_)));
    expect_that!(unit.declarations, len(eq(2)));
    expect_true!(matches!(unit.declarations[1], DeclarationNode::Function(_)));
    let DeclarationNode::Class(class) = &unit.declarations[0] else {
        panic!("expected a class, got {}", unit.declarations[0]);
    };
    expect_that!(class.name, eq("Point"));
    expect_that!(class.members, len(eq(3)));
}

/// The initializer of the variable that the `index`th statement of `body` declares.
fn initializer(body: &BlockStatementNode, index: usize) -> &CollectionLiteralNode {
    let StatementNode::VariableDeclaration(statement) = &body.statements[index] else {
        panic!("expected a variable declaration");
    };
    match statement.variables[0].initializer.as_deref() {
        Some(ExpressionNode::CollectionLiteral(list)) => list,
        other => panic!("expected a collection literal, got {other:?}"),
    }
}

#[gtest]
fn collection_for_elements_produce_for_element_node_and_for_in_element_node() {
    let unit = parse_dart(
        "
void main() {
  final a = [for (var i = 0; i < 10; i++) i];
  final b = [for (final String x in items) x];
  final c = [for (final (k, v) in pairs) k + v];
}
",
    )
    .unwrap();
    let DeclarationNode::Function(function) = &unit.declarations[0] else {
        panic!("expected a function");
    };
    let Some(FunctionBodyNode::Block(body)) = &function.body else {
        panic!("expected a block body");
    };

    let list_a = initializer(&body.block, 0);
    expect_that!(list_a.elements, len(eq(1)));
    let CollectionElementNode::For(for_a) = &list_a.elements[0] else {
        panic!("expected a for element, got {}", list_a.elements[0]);
    };
    expect_true!(matches!(
        for_a.initialization.as_deref(),
        Some(StatementNode::VariableDeclaration(_))
    ));
    expect_true!(matches!(for_a.condition, Some(ExpressionNode::Binary(_))));
    expect_that!(for_a.updates, len(eq(1)));
    expect_true!(matches!(for_a.updates[0], ExpressionNode::Unary(_)));
    expect_true!(matches!(*for_a.body, CollectionElementNode::Expression(_)));

    let list_b = initializer(&body.block, 1);
    expect_that!(list_b.elements, len(eq(1)));
    let CollectionElementNode::ForIn(for_b) = &list_b.elements[0] else {
        panic!("expected a for-in element, got {}", list_b.elements[0]);
    };
    expect_true!(for_b.variable.is_some());
    expect_true!(matches!(for_b.iterable, ExpressionNode::Identifier(_)));
    expect_true!(matches!(*for_b.body, CollectionElementNode::Expression(_)));

    let list_c = initializer(&body.block, 2);
    expect_that!(list_c.elements, len(eq(1)));
    let CollectionElementNode::ForIn(for_c) = &list_c.elements[0] else {
        panic!("expected a for-in element, got {}", list_c.elements[0]);
    };
    expect_true!(matches!(for_c.pattern, Some(PatternNode::Record(_))));
    expect_true!(matches!(for_c.iterable, ExpressionNode::Identifier(_)));
    expect_true!(matches!(*for_c.body, CollectionElementNode::Expression(_)));
}

mod directives {
    use super::*;

    #[gtest]
    fn library_part_of_and_part_directive_nodes() {
        let library = LibraryDirectiveNode {
            name: Some("my_lib".to_string()),
        };
        expect_that!(library.name, some(eq("my_lib")));
        expect_that!(library.to_string(), eq("LibraryDirectiveNode(my_lib)"));

        let part_of = PartOfDirectiveNode {
            library: "parent_lib".to_string(),
        };
        expect_that!(part_of.library, eq("parent_lib"));
        expect_that!(part_of.to_string(), eq("PartOfDirectiveNode(parent_lib)"));

        let part = PartDirectiveNode {
            uri: "foo.dart".to_string(),
        };
        expect_that!(part.uri, eq("foo.dart"));
        expect_that!(part.to_string(), eq("PartDirectiveNode(foo.dart)"));
    }

    #[gtest]
    fn configuration_uri_node_and_import_export_with_combinators() {
        let config = ConfigurationUriNode {
            uri: "io.dart".to_string(),
            name: "dart.library.io".to_string(),
            value: Some("true".to_string()),
        };
        expect_that!(config.uri, eq("io.dart"));
        expect_that!(
            config.to_string(),
            contains_substring("ConfigurationUriNode(if (dart.library.io")
        );

        let show = ShowCombinatorNode {
            identifiers: vec!["a".to_string(), "b".to_string()],
        };
        expect_that!(show.identifiers, elements_are![eq("a"), eq("b")]);
        expect_that!(show.to_string(), eq("ShowCombinatorNode([a, b])"));

        let hide = HideCombinatorNode {
            identifiers: vec!["c".to_string()],
        };
        expect_that!(hide.identifiers, elements_are![eq("c")]);
        expect_that!(hide.to_string(), eq("HideCombinatorNode([c])"));

        let import = ImportDirectiveNode {
            uri: "dart:async".to_string(),
            as_name: Some("async".to_string()),
            combinators: vec![show.clone().into(), hide.into()],
            configurations: vec![config],
            is_deferred: false,
        };
        expect_that!(import.as_name, some(eq("async")));
        expect_that!(import.combinators, len(eq(2)));
        expect_that!(import.combinators[1].identifiers(), elements_are![eq("c")]);
        expect_that!(
            import.to_string(),
            contains_substring("ImportDirectiveNode(dart:async, as: async)")
        );

        let export = ExportDirectiveNode {
            uri: "src/model.dart".to_string(),
            combinators: vec![show.into()],
            ..ExportDirectiveNode::default()
        };
        expect_that!(export.uri, eq("src/model.dart"));
        expect_that!(
            export.to_string(),
            eq("ExportDirectiveNode(src/model.dart)")
        );
    }
}

mod declarations {
    use super::*;

    #[gtest]
    fn mixin_declaration_node_and_extension_declaration_node() {
        let mixin = MixinDeclarationNode {
            name: "MyMixin".to_string(),
            on_types: vec![named("BaseClass")],
            interfaces: vec![named("MyInterface")],
            ..MixinDeclarationNode::default()
        };
        expect_that!(mixin.name, eq("MyMixin"));
        expect_that!(mixin.on_types, len(eq(1)));
        expect_that!(mixin.to_string(), eq("MixinDeclarationNode(MyMixin)"));

        let extension = ExtensionDeclarationNode {
            name: Some("MyExtension".to_string()),
            type_parameters: vec![],
            on_type: named("String"),
            members: vec![],
        };
        expect_that!(extension.name, some(eq("MyExtension")));
        expect_that!(
            extension.to_string(),
            contains_substring("ExtensionDeclarationNode(MyExtension")
        );
    }

    #[gtest]
    fn extension_type_declaration_node_and_enum_declaration_node() {
        let extension_type = ExtensionTypeDeclarationNode {
            name: "Id".to_string(),
            constructor_name: None,
            is_const: false,
            type_parameters: vec![],
            representation_type: named("int"),
            representation_name: "value".to_string(),
            interfaces: vec![],
            members: vec![],
        };
        expect_that!(extension_type.name, eq("Id"));
        expect_that!(extension_type.representation_name, eq("value"));
        expect_that!(
            extension_type.to_string(),
            contains_substring("ExtensionTypeDeclarationNode(Id")
        );

        let constant = |name: &str| EnumConstantNode {
            name: name.to_string(),
            ..EnumConstantNode::default()
        };
        let declaration = EnumDeclarationNode {
            name: "Status".to_string(),
            constants: vec![constant("active"), constant("inactive")],
            ..EnumDeclarationNode::default()
        };
        expect_that!(declaration.constants, len(eq(2)));
        expect_that!(
            declaration.constants[0].to_string(),
            eq("EnumConstantNode(active)")
        );
        expect_that!(
            declaration.to_string(),
            contains_substring("EnumDeclarationNode(Status")
        );
    }

    #[gtest]
    fn constructor_declaration_node_and_initializers() {
        let super_initializer = SuperConstructorInitializerNode {
            constructor_name: Some("named".to_string()),
            arguments: vec![],
        };
        expect_that!(super_initializer.constructor_name, some(eq("named")));
        expect_that!(
            super_initializer.to_string(),
            eq("SuperConstructorInitializerNode(named)")
        );

        let redirect_initializer = RedirectingConstructorInitializerNode {
            constructor_name: Some("other".to_string()),
            arguments: vec![],
        };
        expect_that!(redirect_initializer.constructor_name, some(eq("other")));
        expect_that!(
            redirect_initializer.to_string(),
            contains_substring("RedirectingConstructorInitializerNode")
        );

        let field_initializer = FieldInitializerNode {
            field_name: "x".to_string(),
            value: Box::new(int(10)),
            has_this: false,
        };
        expect_that!(field_initializer.field_name, eq("x"));
        expect_that!(
            field_initializer.to_string(),
            contains_substring("FieldInitializerNode(x = IntegerLiteralNode(10))")
        );

        let assert_initializer = AssertInitializerNode {
            assert_statement: AssertStatementNode {
                condition: Box::new(boolean(true)),
                message: None,
            },
        };
        expect_that!(
            assert_initializer.to_string(),
            contains_substring("AssertInitializerNode")
        );

        let constructor = ConstructorDeclarationNode {
            name: "Point".to_string(),
            constructor_name: Some("origin".to_string()),
            initializers: vec![field_initializer.into()],
            ..ConstructorDeclarationNode::default()
        };
        expect_that!(constructor.name, eq("Point"));
        expect_that!(constructor.constructor_name, some(eq("origin")));
        expect_that!(
            constructor.to_string(),
            contains_substring("ConstructorDeclarationNode(Point.origin)")
        );
    }

    #[gtest]
    fn field_declaration_node_and_type_alias_declaration_node() {
        let field = FieldDeclarationNode {
            variables: vec![VariableDeclaratorNode {
                name: "count".to_string(),
                initializer: Some(Box::new(int(0))),
            }],
            is_static: true,
            ..FieldDeclarationNode::default()
        };
        expect_true!(field.is_static);
        expect_that!(
            field.variables[0].to_string(),
            eq("VariableDeclaratorNode(count = IntegerLiteralNode(0))")
        );
        expect_that!(
            field.to_string(),
            contains_substring("FieldDeclarationNode")
        );

        let alias = TypeAliasDeclarationNode {
            name: "IntList".to_string(),
            type_parameters: vec![],
            r#type: named("List"),
        };
        expect_that!(alias.name, eq("IntList"));
        expect_that!(
            alias.to_string(),
            contains_substring("TypeAliasDeclarationNode(IntList")
        );
    }
}

mod types_and_parameters {
    use super::*;

    #[gtest]
    fn record_type_node_function_type_node_and_type_parameter_node() {
        let record = RecordTypeNode {
            positional_fields: vec![RecordTypeFieldNode {
                r#type: named("int"),
                name: None,
            }],
            named_fields: vec![RecordTypeFieldNode {
                r#type: named("String"),
                name: Some("name".to_string()),
            }],
            is_nullable: false,
        };
        expect_that!(record.positional_fields, len(eq(1)));
        expect_that!(record.named_fields[0].name, some(eq("name")));
        expect_that!(
            record.named_fields[0].to_string(),
            contains_substring("RecordTypeFieldNode")
        );
        expect_that!(record.to_string(), contains_substring("RecordTypeNode"));

        let function = FunctionTypeNode {
            return_type: Some(Box::new(named("void"))),
            parameters: vec![
                SimpleParameterNode {
                    name: "x".to_string(),
                    r#type: Some(named("int")),
                    ..SimpleParameterNode::default()
                }
                .into(),
            ],
            ..FunctionTypeNode::default()
        };
        expect_that!(function.parameters, len(eq(1)));
        expect_that!(function.to_string(), contains_substring("FunctionTypeNode"));

        let type_parameter = TypeParameterNode {
            name: "T".to_string(),
            bound: Some(named("Object")),
        };
        expect_true!(type_parameter.bound.is_some());
        expect_that!(
            type_parameter.to_string(),
            contains_substring("TypeParameterNode(T extends NamedTypeNode(Object))")
        );
    }

    #[gtest]
    fn parameter_nodes_and_function_body_nodes() {
        let simple = SimpleParameterNode {
            name: "x".to_string(),
            r#type: Some(named("int")),
            default_value: Some(Box::new(int(1))),
            is_final: true,
            is_named: true,
            ..SimpleParameterNode::default()
        };
        expect_true!(simple.is_final);
        expect_that!(simple.to_string(), contains_substring("ParameterNode(x"));

        let function_parameter: ParameterNode = FunctionTypedParameterNode {
            name: "cb".to_string(),
            r#type: Some(named("void")),
            ..FunctionTypedParameterNode::default()
        }
        .into();
        expect_that!(function_parameter.name(), eq("cb"));
        expect_that!(
            function_parameter.to_string(),
            eq("FunctionTypedParameterNode(cb)")
        );

        let empty_body: FunctionBodyNode = EmptyFunctionBodyNode.into();
        let expression_body: FunctionBodyNode = ExpressionFunctionBodyNode {
            expression: Box::new(int(42)),
            is_async: false,
            is_generator: false,
        }
        .into();
        let block_body: FunctionBodyNode = BlockFunctionBodyNode::default().into();
        expect_that!(empty_body.to_string(), eq("EmptyFunctionBodyNode()"));
        expect_that!(
            expression_body.to_string(),
            contains_substring("ExpressionFunctionBodyNode")
        );
        expect_that!(block_body.to_string(), eq("BlockFunctionBodyNode()"));
        expect_false!(block_body.is_async() || block_body.is_generator());
    }
}

#[gtest]
fn control_flow_statements_and_expressions() {
    expect_that!(EmptyStatementNode.to_string(), eq("EmptyStatementNode()"));

    let expression_statement = ExpressionStatementNode {
        expression: Box::new(int(1)),
    };
    expect_that!(
        expression_statement.to_string(),
        contains_substring("ExpressionStatementNode")
    );

    let function_statement = FunctionDeclarationStatementNode {
        declaration: FunctionDeclarationNode {
            name: "localFn".to_string(),
            body: Some(EmptyFunctionBodyNode.into()),
            ..FunctionDeclarationNode::default()
        },
    };
    expect_that!(
        function_statement.to_string(),
        contains_substring("FunctionDeclarationStatementNode")
    );

    let if_statement = IfStatementNode {
        condition: Box::new(boolean(true)),
        case_pattern: None,
        when_guard: None,
        then_branch: empty(),
        else_branch: Some(empty()),
    };
    expect_true!(matches!(
        *if_statement.condition,
        ExpressionNode::BooleanLiteral(_)
    ));
    expect_that!(
        if_statement.to_string(),
        contains_substring("IfStatementNode")
    );

    let switch_statement = SwitchStatementNode {
        expression: Box::new(int(1)),
        cases: vec![SwitchPatternCaseNode {
            patterns: vec![constant(1)],
            statements: vec![BreakStatementNode::default().into()],
            ..SwitchPatternCaseNode::default()
        }],
    };
    expect_that!(switch_statement.cases, len(eq(1)));
    expect_that!(
        switch_statement.cases[0].to_string(),
        contains_substring("SwitchPatternCaseNode")
    );
    expect_that!(
        switch_statement.to_string(),
        contains_substring("SwitchStatementNode")
    );

    let for_statement = ForStatementNode {
        initialization: Some(Box::new(
            VariableDeclarationStatementNode {
                variables: vec![VariableDeclaratorNode {
                    name: "i".to_string(),
                    initializer: Some(Box::new(int(0))),
                }],
                ..VariableDeclarationStatementNode::default()
            }
            .into(),
        )),
        condition: Some(Box::new(boolean(true))),
        updates: vec![
            UnaryExpressionNode {
                operator: "++".to_string(),
                operand: Box::new(id("i")),
                is_prefix: false,
            }
            .into(),
        ],
        body: empty(),
    };
    expect_that!(for_statement.updates, len(eq(1)));
    expect_that!(for_statement.to_string(), eq("ForStatementNode()"));

    let while_statement = WhileStatementNode {
        condition: Box::new(boolean(false)),
        body: empty(),
    };
    expect_that!(
        while_statement.to_string(),
        contains_substring("WhileStatementNode")
    );

    let do_while = DoWhileStatementNode {
        body: empty(),
        condition: Box::new(boolean(false)),
    };
    expect_that!(
        do_while.to_string(),
        contains_substring("DoWhileStatementNode")
    );

    let try_statement = TryStatementNode {
        body: BlockStatementNode::default(),
        catch_clauses: vec![CatchClauseNode {
            exception_type: Some(named("Exception")),
            exception_parameter: Some("e".to_string()),
            stack_trace_parameter: Some("st".to_string()),
            body: BlockStatementNode::default(),
        }],
        finally_block: Some(BlockStatementNode::default()),
    };
    expect_that!(try_statement.catch_clauses, len(eq(1)));
    expect_that!(
        try_statement.catch_clauses[0].to_string(),
        contains_substring("CatchClauseNode")
    );
    expect_that!(try_statement.to_string(), eq("TryStatementNode()"));

    let return_statement = ReturnStatementNode {
        expression: Some(Box::new(int(5))),
    };
    let break_statement = BreakStatementNode {
        label: Some("loop".to_string()),
    };
    let continue_statement = ContinueStatementNode {
        label: Some("loop".to_string()),
    };
    let yield_statement = YieldStatementNode {
        expression: Box::new(int(1)),
        is_star: true,
    };
    let assert_statement = AssertStatementNode {
        condition: Box::new(boolean(true)),
        message: Some(Box::new(text("msg"))),
    };
    let labeled_statement = LabeledStatementNode {
        label: "loop".to_string(),
        statement: empty(),
    };
    expect_that!(
        return_statement.to_string(),
        contains_substring("ReturnStatementNode")
    );
    expect_that!(break_statement.to_string(), eq("BreakStatementNode(loop)"));
    expect_that!(
        continue_statement.to_string(),
        eq("ContinueStatementNode(loop)")
    );
    expect_that!(
        RethrowStatementNode.to_string(),
        eq("RethrowStatementNode()")
    );
    expect_that!(
        yield_statement.to_string(),
        contains_substring("YieldStatementNode(IntegerLiteralNode(1), isStar: true)")
    );
    expect_that!(
        assert_statement.to_string(),
        contains_substring("AssertStatementNode")
    );
    expect_that!(
        labeled_statement.to_string(),
        contains_substring("LabeledStatementNode(loop)")
    );
}

mod expressions_elements_and_literals {
    use super::*;

    #[gtest]
    fn literals_and_basic_expressions() {
        let symbol = SymbolLiteralNode {
            value: "sym".to_string(),
        };
        // Dart's test uses 3.14, which clippy takes for an approximate pi.
        expect_that!(
            DoubleLiteralNode { value: 2.75 }.to_string(),
            eq("DoubleLiteralNode(2.75)")
        );
        expect_that!(boolean(false).to_string(), eq("BooleanLiteralNode(false)"));
        expect_that!(
            text("abc").to_string(),
            eq("StringLiteralNode(abc, isRaw: false)")
        );
        expect_that!(symbol.to_string(), eq("SymbolLiteralNode(#sym)"));
        expect_that!(NullLiteralNode.to_string(), eq("NullLiteralNode()"));

        let interpolation = InterpolatedStringNode {
            parts: vec![text("val="), id("x")],
        };
        expect_that!(interpolation.parts, len(eq(2)));
        expect_that!(
            interpolation.parts[0].to_string(),
            contains_substring("StringLiteralNode(val=")
        );
        expect_that!(interpolation.parts[1].to_string(), eq("IdentifierNode(x)"));
        expect_that!(
            interpolation.to_string(),
            contains_substring("InterpolatedStringNode")
        );

        let set_map = CollectionLiteralNode {
            elements: vec![
                MapEntryElementNode {
                    key: text("a"),
                    value: int(1),
                    is_key_null_aware: false,
                    is_value_null_aware: false,
                }
                .into(),
            ],
            ..CollectionLiteralNode::default()
        };
        expect_that!(set_map.elements, len(eq(1)));
        expect_that!(
            set_map.elements[0].to_string(),
            contains_substring("MapEntryElementNode")
        );
        expect_that!(
            set_map.to_string(),
            contains_substring("CollectionLiteralNode")
        );

        let record = RecordLiteralNode {
            fields: vec![
                RecordLiteralFieldNode {
                    name: None,
                    value: int(1),
                },
                RecordLiteralFieldNode {
                    name: Some("b".to_string()),
                    value: text("2"),
                },
            ],
            is_const: false,
        };
        expect_that!(record.fields, len(eq(2)));
        expect_that!(
            record.fields[0].to_string(),
            contains_substring("RecordLiteralFieldNode")
        );
        expect_that!(record.to_string(), contains_substring("RecordLiteralNode"));
    }

    #[gtest]
    fn complex_operators_invocations_and_elements() {
        let conditional = ConditionalExpressionNode {
            condition: Box::new(boolean(true)),
            then_expression: Box::new(int(1)),
            else_expression: Box::new(int(2)),
        };
        expect_that!(
            conditional.to_string(),
            contains_substring("ConditionalExpressionNode")
        );

        let cascade = CascadeExpressionNode {
            target: Box::new(id("sb")),
            cascade_sections: vec![
                InvocationExpressionNode {
                    target: Box::new(id("write")),
                    type_arguments: vec![],
                    arguments: vec![ArgumentNode {
                        name: None,
                        value: text("hi"),
                    }],
                }
                .into(),
            ],
            is_null_aware: false,
        };
        expect_that!(cascade.cascade_sections, len(eq(1)));
        expect_that!(
            cascade.to_string(),
            contains_substring("CascadeExpressionNode")
        );

        let property = PropertyAccessNode {
            target: Box::new(id("a")),
            property_name: "b".to_string(),
            is_null_aware: false,
        };
        let index = IndexExpressionNode {
            target: Box::new(id("a")),
            index: Box::new(int(0)),
            is_null_aware: false,
        };
        let parenthesized = ParenthesizedExpressionNode {
            expression: Box::new(int(1)),
        };
        expect_that!(
            property.to_string(),
            eq("PropertyAccessNode(IdentifierNode(a).b)")
        );
        expect_that!(
            index.to_string(),
            eq("IndexExpressionNode(IdentifierNode(a)[IntegerLiteralNode(0)])")
        );
        expect_that!(
            parenthesized.to_string(),
            eq("ParenthesizedExpressionNode(IntegerLiteralNode(1))")
        );
        expect_that!(ThisExpressionNode.to_string(), eq("ThisExpressionNode()"));
        expect_that!(SuperExpressionNode.to_string(), eq("SuperExpressionNode()"));

        let invocation = InvocationExpressionNode {
            target: Box::new(id("f")),
            type_arguments: vec![],
            arguments: vec![],
        };
        expect_that!(
            invocation.to_string(),
            contains_substring("InvocationExpressionNode")
        );

        let type_test = TypeTestExpressionNode {
            expression: Box::new(id("x")),
            r#type: named("int"),
            is_negated: true,
        };
        expect_true!(type_test.is_negated);
        expect_that!(
            type_test.to_string(),
            contains_substring("TypeTestExpressionNode(IdentifierNode(x) is! NamedTypeNode(int))")
        );

        let cast = TypeCastExpressionNode {
            expression: Box::new(id("x")),
            r#type: named("num"),
        };
        expect_that!(
            cast.to_string(),
            contains_substring("TypeCastExpressionNode")
        );

        let throw = ThrowExpressionNode {
            expression: Box::new(id("e")),
        };
        expect_that!(throw.to_string(), contains_substring("ThrowExpressionNode"));

        let assignment = BinaryExpressionNode {
            left: Box::new(id("x")),
            operator: "=".to_string(),
            right: Box::new(int(1)),
        };
        expect_that!(
            assignment.to_string(),
            contains_substring("BinaryExpressionNode")
        );

        let spread = SpreadElementNode {
            expression: id("list"),
            is_null_aware: true,
        };
        expect_true!(spread.is_null_aware);
        expect_that!(
            spread.to_string(),
            eq("SpreadElementNode(...?IdentifierNode(list))")
        );

        let element = |value| {
            Box::new(CollectionElementNode::from(ExpressionElementNode {
                expression: int(value),
                is_null_aware: false,
            }))
        };
        let if_element = IfElementNode {
            condition: boolean(true),
            case_pattern: None,
            when_guard: None,
            then_element: element(1),
            else_element: Some(element(2)),
        };
        expect_true!(if_element.else_element.is_some());
        expect_that!(if_element.to_string(), contains_substring("IfElementNode"));
    }
}

#[gtest]
fn pattern_nodes() {
    let declared = VariablePatternNode {
        name: "val".to_string(),
        r#type: Some(named("int")),
        is_final: true,
        is_var: false,
    };
    expect_true!(declared.is_final);
    expect_that!(
        declared.to_string(),
        contains_substring("VariablePatternNode(val")
    );

    let relational = |operator: &str, value| RelationalPatternNode {
        operator: operator.to_string(),
        operand: Box::new(int(value)),
    };
    let greater = relational(">", 0);
    expect_that!(greater.operator, eq(">"));
    expect_that!(
        greater.to_string(),
        eq("RelationalPatternNode(> IntegerLiteralNode(0))")
    );

    let cast = CastPatternNode {
        pattern: Box::new(variable("v")),
        r#type: named("num"),
    };
    expect_that!(cast.to_string(), contains_substring("CastPatternNode"));

    let null_check = NullCheckPatternNode {
        pattern: Box::new(variable("v")),
    };
    let null_assert = NullAssertPatternNode {
        pattern: Box::new(variable("v")),
    };
    expect_that!(
        null_check.to_string(),
        contains_substring("NullCheckPatternNode")
    );
    expect_that!(
        null_assert.to_string(),
        contains_substring("NullAssertPatternNode")
    );

    let and = LogicalPatternNode {
        left: Box::new(greater.into()),
        operator: "&&".to_string(),
        right: Box::new(relational("<", 10).into()),
    };
    expect_that!(and.to_string(), contains_substring("LogicalPatternNode"));

    let or = LogicalPatternNode {
        left: Box::new(constant(1)),
        operator: "||".to_string(),
        right: Box::new(constant(2)),
    };
    expect_that!(or.to_string(), contains_substring("LogicalPatternNode"));

    let parenthesized = ParenthesizedPatternNode {
        pattern: Box::new(constant(1)),
    };
    expect_that!(
        parenthesized.to_string(),
        contains_substring("ParenthesizedPatternNode")
    );

    let list = ListPatternNode {
        elements: vec![constant(1), RestPatternNode::default().into()],
        ..ListPatternNode::default()
    };
    expect_that!(list.elements, len(eq(2)));
    expect_that!(list.elements[1].to_string(), eq("RestPatternNode(null)"));
    expect_that!(list.to_string(), contains_substring("ListPatternNode"));

    let map = MapPatternNode {
        entries: vec![MapPatternEntryNode {
            key: text("k"),
            value: constant(1),
        }],
        ..MapPatternNode::default()
    };
    expect_that!(map.entries, len(eq(1)));
    expect_that!(
        map.entries[0].to_string(),
        contains_substring("MapPatternEntryNode")
    );
    expect_that!(map.to_string(), contains_substring("MapPatternNode"));

    let record_field = PatternFieldNode {
        pattern: constant(1),
        name: Some("x".to_string()),
    };
    expect_that!(record_field.name, some(eq("x")));
    expect_that!(
        record_field.to_string(),
        contains_substring("PatternFieldNode")
    );

    let object_field = PatternFieldNode {
        name: Some("length".to_string()),
        pattern: constant(5),
    };
    expect_that!(object_field.name, some(eq("length")));
    expect_that!(
        object_field.to_string(),
        contains_substring("PatternFieldNode")
    );

    let object = ObjectPatternNode {
        r#type: named("String"),
        fields: vec![object_field],
    };
    expect_that!(object.fields, len(eq(1)));
    expect_that!(object.to_string(), contains_substring("ObjectPatternNode"));
}

#[gtest]
fn to_string_representations() {
    let annotation = AnnotationNode {
        name: "override".to_string(),
        arguments: vec![ArgumentNode {
            name: None,
            value: int(1),
        }],
    };
    expect_that!(
        annotation.to_string(),
        eq("AnnotationNode(@override([ArgumentNode(IntegerLiteralNode(1))]))")
    );
    expect_that!(
        CompilationUnitNode::default().to_string(),
        eq("CompilationUnitNode(directives: 0, declarations: 0)")
    );
    let class = ClassDeclarationNode {
        name: "C".to_string(),
        ..ClassDeclarationNode::default()
    };
    expect_that!(
        class.to_string(),
        eq("ClassDeclarationNode(C, modifiers: [])")
    );
    expect_that!(
        BlockStatementNode::default().to_string(),
        eq("BlockStatementNode(0 statements)")
    );
    let declaration = VariableDeclarationStatementNode {
        variables: vec![VariableDeclaratorNode {
            name: "x".to_string(),
            initializer: None,
        }],
        ..VariableDeclarationStatementNode::default()
    };
    expect_that!(
        declaration.to_string(),
        contains_substring("VariableDeclarationStatementNode")
    );
    let pattern_declaration = PatternVariableDeclarationStatementNode {
        keyword: "final".to_string(),
        pattern: Box::new(variable("x")),
        expression: Box::new(int(1)),
    };
    expect_that!(
        pattern_declaration.to_string(),
        contains_substring("PatternVariableDeclarationStatementNode")
    );
    let for_in = ForInStatementNode {
        variable: None,
        pattern: None,
        iterable: Box::new(id("items")),
        body: empty(),
        is_async: false,
    };
    expect_that!(for_in.to_string(), eq("ForInStatementNode()"));
    expect_that!(
        WildcardPatternNode::default().to_string(),
        eq("WildcardPatternNode(null)")
    );
    expect_that!(
        RecordPatternNode::default().to_string(),
        eq("RecordPatternNode([])")
    );
    let unary = UnaryExpressionNode {
        operator: "-".to_string(),
        operand: Box::new(id("x")),
        is_prefix: true,
    };
    expect_that!(
        unary.to_string(),
        eq("UnaryExpressionNode(-IdentifierNode(x))")
    );
    let if_null = IfNullExpressionNode {
        left: Box::new(id("a")),
        right: Box::new(id("b")),
    };
    expect_that!(
        if_null.to_string(),
        eq("IfNullExpressionNode(IdentifierNode(a) ?? IdentifierNode(b))")
    );
    expect_that!(
        EmptyFunctionBodyNode.to_string(),
        eq("EmptyFunctionBodyNode()")
    );
    let await_expression = AwaitExpressionNode {
        expression: Box::new(id("f")),
    };
    expect_that!(
        await_expression.to_string(),
        eq("AwaitExpressionNode(IdentifierNode(f))")
    );
    let case = SwitchExpressionCaseNode {
        pattern: WildcardPatternNode::default().into(),
        when_guard: None,
        body: int(0),
    };
    expect_that!(
        case.to_string(),
        contains_substring("SwitchExpressionCaseNode")
    );
    let switch = SwitchExpressionNode {
        expression: Box::new(id("x")),
        cases: vec![case],
    };
    expect_that!(
        switch.to_string(),
        contains_substring("SwitchExpressionNode")
    );
    let element = ExpressionElementNode {
        expression: int(1),
        is_null_aware: true,
    };
    expect_that!(
        element.to_string(),
        eq("ExpressionElementNode(?IntegerLiteralNode(1))")
    );
    let body = || {
        Box::new(CollectionElementNode::from(ExpressionElementNode {
            expression: int(1),
            is_null_aware: false,
        }))
    };
    let for_element = ForElementNode {
        initialization: None,
        condition: None,
        updates: vec![],
        body: body(),
    };
    expect_that!(for_element.to_string(), eq("ForElementNode()"));
    let for_in_element = ForInElementNode {
        variable: None,
        pattern: None,
        iterable: id("items"),
        body: body(),
        is_async: false,
    };
    expect_that!(for_in_element.to_string(), eq("ForInElementNode()"));
    let function = FunctionExpressionNode {
        type_parameters: vec![],
        parameters: vec![],
        body: EmptyFunctionBodyNode.into(),
    };
    expect_that!(function.to_string(), eq("FunctionExpressionNode([])"));
}

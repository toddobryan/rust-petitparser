//! Dart's `test/python/ast_test.dart`. Where Dart checks that a `toString` contains a prefix,
//! these check the whole string.

use googletest::prelude::*;

use super::ast::*;
use super::parser::parse_python;

fn name(id: &str) -> ExpressionNode {
    NameNode { id: id.to_string() }.into()
}

fn int(value: i64) -> ExpressionNode {
    ConstantNode {
        value: ConstantValue::Int(value),
    }
    .into()
}

fn boolean(value: bool) -> ExpressionNode {
    ConstantNode {
        value: ConstantValue::Bool(value),
    }
    .into()
}

fn text(value: &str) -> ExpressionNode {
    ConstantNode {
        value: ConstantValue::Str(value.to_string()),
    }
    .into()
}

fn boxed(node: ExpressionNode) -> Box<ExpressionNode> {
    Box::new(node)
}

fn pass() -> StatementNode {
    PassNode.into()
}

fn value_pattern(value: i64) -> PatternNode {
    MatchValueNode {
        value: boxed(int(value)),
    }
    .into()
}

// Python AST verification

#[gtest]
fn parse_python_produces_structured_module_node() {
    let module = parse_python(
        "import math\n\
         class Point:\n    \
             def __init__(self, x: float, y: float):\n        \
                 self.x = x\n        \
                 self.y = y\n    \
             def distance(self, other: Point) -> float:\n        \
                 return math.hypot(self.x - other.x, self.y - other.y)\n\
         def main():\n    \
             p1 = Point(0.0, 0.0)\n    \
             p2 = Point(3.0, 4.0)\n    \
             print(p1.distance(p2))\n",
    )
    .unwrap();
    assert_that!(module.body.len(), eq(3));

    // 1. Import
    let StatementNode::Import(import) = &module.body[0] else {
        panic!("expected an ImportNode, got {}", module.body[0]);
    };
    expect_that!(import.names[0].name, eq("math"));

    // 2. Class
    let StatementNode::ClassDef(class) = &module.body[1] else {
        panic!("expected a ClassDefNode, got {}", module.body[1]);
    };
    expect_that!(class.name, eq("Point"));
    let [
        StatementNode::FunctionDef(init),
        StatementNode::FunctionDef(distance),
    ] = class.body.as_slice()
    else {
        panic!("expected two FunctionDefNodes in {class}");
    };
    expect_that!(init.name, eq("__init__"));
    expect_that!(
        init.args.args,
        elements_are![
            field!(ArgNode.arg, eq("self")),
            field!(ArgNode.arg, eq("x")),
            field!(ArgNode.arg, eq("y")),
        ]
    );
    expect_that!(distance.name, eq("distance"));
    expect_that!(distance.returns, eq(&Some(boxed(name("float")))));
    expect_that!(distance.body[0], matches_pattern!(StatementNode::Return(_)));

    // 3. Function main
    let StatementNode::FunctionDef(main) = &module.body[2] else {
        panic!("expected a FunctionDefNode, got {}", module.body[2]);
    };
    expect_that!(main.name, eq("main"));
    expect_that!(
        main.body,
        elements_are![
            matches_pattern!(StatementNode::Assign(_)),
            matches_pattern!(StatementNode::Assign(_)),
            matches_pattern!(StatementNode::ExprStatement(_)),
        ]
    );
}

#[gtest]
fn pattern_matching_ast() {
    let module = parse_python(
        "match command:\n    \
             case \"quit\":\n        \
                 exit()\n    \
             case [\"go\", direction]:\n        \
                 move(direction)\n    \
             case _:\n        \
                 pass\n",
    )
    .unwrap();
    let [StatementNode::Match(node)] = module.body.as_slice() else {
        panic!("expected one MatchNode in {module}");
    };
    expect_that!(*node.subject, eq(&name("command")));
    expect_that!(
        node.cases,
        elements_are![
            field!(
                MatchCaseNode.pattern,
                matches_pattern!(PatternNode::Value(_))
            ),
            field!(
                MatchCaseNode.pattern,
                matches_pattern!(PatternNode::Sequence(_))
            ),
            field!(
                MatchCaseNode.pattern,
                matches_pattern!(PatternNode::Star(_))
            ),
        ]
    );
}

#[gtest]
fn pep_695_generic_function_ast() {
    let module = parse_python("def identity[T: str](x: T) -> T:\n    return x\n").unwrap();
    let [StatementNode::FunctionDef(function)] = module.body.as_slice() else {
        panic!("expected one FunctionDefNode in {module}");
    };
    expect_that!(function.name, eq("identity"));
    let [TypeParamNode::TypeVar(t)] = function.type_params.as_slice() else {
        panic!("expected one TypeVarParamNode");
    };
    expect_that!(t.name, eq("T"));
    expect_that!(t.bound, eq(&Some(boxed(name("str")))));
}

// root and module nodes

#[gtest]
fn module_node() {
    let node = ModuleNode { body: vec![pass()] };
    expect_that!(node.to_string(), eq("ModuleNode(body: 1 statements)"));
}

#[gtest]
fn interactive_node() {
    let node = InteractiveNode {
        body: vec![pass(), BreakNode.into()],
    };
    expect_that!(node.to_string(), eq("InteractiveNode(body: 2 statements)"));
}

#[gtest]
fn expression_module_node() {
    let node = ExpressionModuleNode { body: int(42) };
    expect_that!(
        node.to_string(),
        eq("ExpressionModuleNode(ConstantNode(42))")
    );
}

// statement nodes

#[gtest]
fn async_function_def_node() {
    let node = AsyncFunctionDefNode {
        name: "fetch".to_string(),
        args: ArgumentsNode::default(),
        body: vec![pass()],
        decorator_list: vec![name("dec")],
        returns: Some(boxed(name("int"))),
        type_params: vec![],
    };
    expect_that!(
        node.to_string(),
        eq(
            "AsyncFunctionDefNode(name: fetch, args: ArgumentsNode(pos: [], defaults: []), body: 1)"
        )
    );
}

#[gtest]
fn delete_node() {
    let node = DeleteNode {
        targets: vec![name("x")],
    };
    expect_that!(node.to_string(), eq("DeleteNode([NameNode(x)])"));
}

#[gtest]
fn assign_aug_assign_and_ann_assign_nodes() {
    let assign = AssignNode {
        targets: vec![name("x")],
        value: boxed(int(1)),
    };
    expect_that!(
        assign.to_string(),
        eq("AssignNode(targets: [NameNode(x)], value: ConstantNode(1))")
    );
    let aug = AugAssignNode {
        target: boxed(name("x")),
        operator: "+=".to_string(),
        value: boxed(int(2)),
    };
    expect_that!(
        aug.to_string(),
        eq("AugAssignNode(NameNode(x) += ConstantNode(2))")
    );
    let ann = AnnAssignNode {
        target: boxed(name("x")),
        annotation: boxed(name("int")),
        value: Some(boxed(int(3))),
    };
    expect_that!(
        ann.to_string(),
        eq("AnnAssignNode(NameNode(x): NameNode(int) = ConstantNode(3))")
    );
}

#[gtest]
fn type_alias_node() {
    let node = TypeAliasNode {
        name: boxed(name("Vector")),
        value: boxed(name("list")),
        type_params: vec![
            TypeVarParamNode {
                name: "T".to_string(),
                bound: None,
                default_value: None,
            }
            .into(),
        ],
    };
    expect_that!(
        node.to_string(),
        eq("TypeAliasNode(name: NameNode(Vector), value: NameNode(list))")
    );
}

#[gtest]
fn for_and_async_for_nodes() {
    let for_node = ForNode {
        target: boxed(name("i")),
        iter: boxed(name("items")),
        body: vec![pass()],
        orelse: vec![BreakNode.into()],
    };
    expect_that!(
        for_node.to_string(),
        eq("ForNode(target: NameNode(i), in: NameNode(items), body: 1)")
    );
    let async_for = AsyncForNode {
        target: boxed(name("x")),
        iter: boxed(name("stream")),
        body: vec![pass()],
        orelse: vec![],
    };
    expect_that!(
        async_for.to_string(),
        eq("AsyncForNode(target: NameNode(x), in: NameNode(stream), body: 1)")
    );
}

#[gtest]
fn while_and_if_nodes() {
    let while_node = WhileNode {
        test: boxed(boolean(true)),
        body: vec![pass()],
        orelse: vec![pass()],
    };
    expect_that!(
        while_node.to_string(),
        eq("WhileNode(test: ConstantNode(true), body: 1)")
    );
    let if_node = IfNode {
        test: boxed(boolean(false)),
        body: vec![pass()],
        orelse: vec![ContinueNode.into()],
    };
    expect_that!(
        if_node.to_string(),
        eq("IfNode(test: ConstantNode(false), body: 1)")
    );
}

#[gtest]
fn with_and_async_with_nodes() {
    let item = |context: &str| WithItemNode {
        context_expr: boxed(name(context)),
        optional_vars: None,
    };
    let with_node = WithNode {
        items: vec![item("lock")],
        body: vec![pass()],
    };
    expect_that!(
        with_node.to_string(),
        eq("WithNode(items: [WithItemNode(NameNode(lock) as null)], body: 1)")
    );
    let async_with = AsyncWithNode {
        items: vec![item("async_lock")],
        body: vec![pass()],
    };
    expect_that!(
        async_with.to_string(),
        eq("AsyncWithNode(items: [WithItemNode(NameNode(async_lock) as null)], body: 1)")
    );
}

#[gtest]
fn raise_node() {
    let node = RaiseNode {
        exc: Some(boxed(name("ValueError"))),
        cause: Some(boxed(name("err"))),
    };
    expect_that!(
        node.to_string(),
        eq("RaiseNode(exc: NameNode(ValueError), cause: NameNode(err))")
    );
    expect_that!(
        RaiseNode::default().to_string(),
        eq("RaiseNode(exc: null, cause: null)")
    );
}

#[gtest]
fn try_and_try_star_nodes() {
    let handler = |type_name: &str| ExceptHandlerNode {
        r#type: Some(boxed(name(type_name))),
        name: None,
        body: vec![pass()],
    };
    let try_node = TryNode {
        body: vec![pass()],
        handlers: vec![handler("Exception")],
        orelse: vec![pass()],
        finalbody: vec![pass()],
    };
    expect_that!(try_node.to_string(), eq("TryNode(body: 1, handlers: 1)"));
    let try_star = TryStarNode {
        body: vec![pass()],
        handlers: vec![handler("ExceptionGroup")],
        orelse: vec![],
        finalbody: vec![],
    };
    expect_that!(
        try_star.to_string(),
        eq("TryStarNode(body: 1, handlers: 1)")
    );
}

#[gtest]
fn assert_node() {
    let node = AssertNode {
        test: boxed(boolean(true)),
        msg: Some(boxed(text("failed"))),
    };
    expect_that!(
        node.to_string(),
        eq("AssertNode(test: ConstantNode(true), msg: ConstantNode(failed))")
    );
}

#[gtest]
fn import_from_node() {
    let node = ImportFromNode {
        module: Some("math".to_string()),
        names: vec![AliasNode {
            name: "sqrt".to_string(),
            asname: Some("sq".to_string()),
        }],
        level: 0,
    };
    expect_that!(
        node.to_string(),
        eq("ImportFromNode(module: math, names: [AliasNode(sqrt as sq)], level: 0)")
    );
}

#[gtest]
fn global_and_nonlocal_nodes() {
    let global = GlobalNode {
        names: vec!["a".to_string(), "b".to_string()],
    };
    expect_that!(global.to_string(), eq("GlobalNode([a, b])"));
    let nonlocal = NonlocalNode {
        names: vec!["c".to_string()],
    };
    expect_that!(nonlocal.to_string(), eq("NonlocalNode([c])"));
}

#[gtest]
fn pass_break_and_continue_nodes() {
    expect_that!(PassNode.to_string(), eq("PassNode()"));
    expect_that!(BreakNode.to_string(), eq("BreakNode()"));
    expect_that!(ContinueNode.to_string(), eq("ContinueNode()"));
}

// expression nodes

#[gtest]
fn bool_op_and_named_expr_nodes() {
    let bool_op = BoolOpNode {
        operator: "and".to_string(),
        values: vec![boolean(true), boolean(false)],
    };
    expect_that!(
        bool_op.to_string(),
        eq("BoolOpNode(and, [ConstantNode(true), ConstantNode(false)])")
    );
    let named = NamedExprNode {
        target: boxed(name("x")),
        value: boxed(int(10)),
    };
    expect_that!(
        named.to_string(),
        eq("NamedExprNode(NameNode(x) := ConstantNode(10))")
    );
}

#[gtest]
fn bin_op_and_unary_op_nodes() {
    let bin = BinOpNode {
        left: boxed(int(1)),
        operator: "+".to_string(),
        right: boxed(int(2)),
    };
    expect_that!(
        bin.to_string(),
        eq("BinOpNode(ConstantNode(1) + ConstantNode(2))")
    );
    let unary = UnaryOpNode {
        operator: "-".to_string(),
        operand: boxed(int(5)),
    };
    expect_that!(unary.to_string(), eq("UnaryOpNode(- ConstantNode(5))"));
}

#[gtest]
fn lambda_and_if_exp_nodes() {
    let lambda = LambdaNode {
        args: Box::default(),
        body: boxed(int(42)),
    };
    expect_that!(
        lambda.to_string(),
        eq("LambdaNode(ArgumentsNode(pos: [], defaults: []): ConstantNode(42))")
    );
    let if_exp = IfExpNode {
        body: boxed(int(1)),
        test: boxed(boolean(true)),
        orelse: boxed(int(2)),
    };
    expect_that!(
        if_exp.to_string(),
        eq("IfExpNode(ConstantNode(1) if ConstantNode(true) else ConstantNode(2))")
    );
}

#[gtest]
fn dict_and_set_nodes() {
    let dict = DictNode {
        keys: vec![Some(text("k"))],
        values: vec![text("v")],
    };
    expect_that!(dict.to_string(), eq("DictNode(pairs: 1)"));
    let set = SetNode {
        elements: vec![int(1), int(2)],
    };
    expect_that!(
        set.to_string(),
        eq("SetNode([ConstantNode(1), ConstantNode(2)])")
    );
}

#[gtest]
fn comprehension_nodes() {
    let comp = ComprehensionNode {
        target: boxed(name("x")),
        iter: boxed(name("xs")),
        ifs: vec![boolean(true)],
        is_async: false,
    };
    let shown = "ComprehensionNode(for NameNode(x) in NameNode(xs))";
    expect_that!(comp.to_string(), eq(shown));
    let list_comp = ListCompNode {
        element: boxed(name("x")),
        generators: vec![comp.clone()],
    };
    expect_that!(
        list_comp.to_string(),
        eq(&format!("ListCompNode(NameNode(x), [{shown}])"))
    );
    let set_comp = SetCompNode {
        element: boxed(name("x")),
        generators: vec![comp.clone()],
    };
    expect_that!(
        set_comp.to_string(),
        eq(&format!("SetCompNode(NameNode(x), [{shown}])"))
    );
    let dict_comp = DictCompNode {
        key: boxed(name("k")),
        value: boxed(name("v")),
        generators: vec![comp.clone()],
    };
    expect_that!(
        dict_comp.to_string(),
        eq(&format!(
            "DictCompNode(NameNode(k): NameNode(v), [{shown}])"
        ))
    );
    let gen_exp = GeneratorExpNode {
        element: boxed(name("x")),
        generators: vec![comp.clone()],
    };
    expect_that!(
        gen_exp.to_string(),
        eq(&format!("GeneratorExpNode(NameNode(x), [{shown}])"))
    );
    let async_comp = ComprehensionNode {
        is_async: true,
        ..comp
    };
    expect_that!(
        async_comp.to_string(),
        eq("ComprehensionNode(async for NameNode(x) in NameNode(xs))")
    );
}

#[gtest]
fn await_yield_and_yield_from_nodes() {
    let await_node = AwaitNode {
        value: boxed(name("f")),
    };
    expect_that!(await_node.to_string(), eq("AwaitNode(NameNode(f))"));
    let yield_node = YieldNode {
        value: Some(boxed(int(1))),
    };
    expect_that!(yield_node.to_string(), eq("YieldNode(ConstantNode(1))"));
    let yield_from = YieldFromNode {
        value: boxed(name("gen")),
    };
    expect_that!(yield_from.to_string(), eq("YieldFromNode(NameNode(gen))"));
}

#[gtest]
fn compare_node() {
    let cmp = CompareNode {
        left: boxed(int(1)),
        operators: vec!["<".to_string(), "<=".to_string()],
        comparators: vec![int(2), int(3)],
    };
    expect_that!(
        cmp.to_string(),
        eq("CompareNode(ConstantNode(1), ops: [<, <=], comps: [ConstantNode(2), ConstantNode(3)])")
    );
}

#[gtest]
fn call_and_keyword_nodes() {
    let keyword = KeywordNode {
        arg: Some("kw".to_string()),
        value: boxed(int(2)),
    };
    expect_that!(keyword.to_string(), eq("KeywordNode(kw=ConstantNode(2))"));
    let call = CallNode {
        function: boxed(name("func")),
        args: vec![int(1)],
        keywords: vec![keyword],
    };
    expect_that!(
        call.to_string(),
        eq(
            "CallNode(NameNode(func), args: [ConstantNode(1)], kw: [KeywordNode(kw=ConstantNode(2))])"
        )
    );
    let double_star = KeywordNode {
        arg: None,
        value: boxed(name("rest")),
    };
    expect_that!(double_star.to_string(), eq("KeywordNode(**NameNode(rest))"));
}

#[gtest]
fn formatted_value_and_joined_str_nodes() {
    let formatted = FormattedValueNode {
        value: boxed(name("x")),
        conversion: Some("r".to_string()),
        format_spec: Some(".2f".to_string()),
    };
    expect_that!(
        formatted.to_string(),
        eq("FormattedValueNode(NameNode(x), conv: r, spec: .2f)")
    );
    let joined = JoinedStrNode {
        values: vec![text("hello")],
    };
    expect_that!(
        joined.to_string(),
        eq("JoinedStrNode([ConstantNode(hello)])")
    );
}

#[gtest]
fn attribute_subscript_starred_list_tuple_and_slice_nodes() {
    let attr = AttributeNode {
        value: boxed(name("obj")),
        attribute: "prop".to_string(),
    };
    expect_that!(attr.to_string(), eq("AttributeNode(NameNode(obj).prop)"));
    let sub = SubscriptNode {
        value: boxed(name("lst")),
        slice: boxed(int(0)),
    };
    expect_that!(
        sub.to_string(),
        eq("SubscriptNode(NameNode(lst)[ConstantNode(0)])")
    );
    let starred = StarredNode {
        value: boxed(name("args")),
    };
    expect_that!(starred.to_string(), eq("StarredNode(*NameNode(args))"));
    let list = ListNode {
        elements: vec![int(1)],
    };
    expect_that!(list.to_string(), eq("ListNode([ConstantNode(1)])"));
    let tuple = TupleNode {
        elements: vec![int(2)],
    };
    expect_that!(tuple.to_string(), eq("TupleNode([ConstantNode(2)])"));
    let slice = SliceNode {
        lower: Some(boxed(int(1))),
        upper: Some(boxed(int(5))),
        step: Some(boxed(int(2))),
    };
    expect_that!(
        slice.to_string(),
        eq("SliceNode(ConstantNode(1):ConstantNode(5):ConstantNode(2))")
    );
}

#[gtest]
fn constant_values_show_as_dart_shows_them() {
    let shown = |value| ConstantNode { value }.to_string();
    expect_that!(shown(ConstantValue::None), eq("ConstantNode(null)"));
    expect_that!(shown(ConstantValue::Bool(true)), eq("ConstantNode(true)"));
    expect_that!(shown(ConstantValue::Int(-7)), eq("ConstantNode(-7)"));
    expect_that!(shown(ConstantValue::Float(1.0)), eq("ConstantNode(1.0)"));
    expect_that!(shown(ConstantValue::Float(2.5)), eq("ConstantNode(2.5)"));
    expect_that!(
        shown(ConstantValue::Str("a b".to_string())),
        eq("ConstantNode(a b)")
    );
}

// pattern matching nodes

#[gtest]
fn singleton_mapping_class_as_and_or_pattern_nodes() {
    let singleton = MatchSingletonNode { value: None };
    expect_that!(singleton.to_string(), eq("MatchSingletonNode(null)"));
    let mapping = MatchMappingNode {
        keys: vec![text("key")],
        patterns: vec![
            MatchValueNode {
                value: boxed(text("val")),
            }
            .into(),
        ],
        rest: Some("rest".to_string()),
    };
    expect_that!(
        mapping.to_string(),
        eq("MatchMappingNode(keys: [ConstantNode(key)], \
            patterns: [MatchValueNode(ConstantNode(val))], rest: rest)")
    );
    let class = MatchClassNode {
        cls: boxed(name("Point")),
        patterns: vec![value_pattern(0)],
        kwd_attrs: vec!["y".to_string()],
        kwd_patterns: vec![value_pattern(0)],
    };
    expect_that!(
        class.to_string(),
        eq("MatchClassNode(cls: NameNode(Point), patterns: [MatchValueNode(ConstantNode(0))])")
    );
    let as_node = MatchAsNode {
        pattern: Some(Box::new(value_pattern(1))),
        name: Some("x".to_string()),
    };
    expect_that!(
        as_node.to_string(),
        eq("MatchAsNode(pattern: MatchValueNode(ConstantNode(1)), as: x)")
    );
    let or_node = MatchOrNode {
        patterns: vec![value_pattern(1), value_pattern(2)],
    };
    expect_that!(
        or_node.to_string(),
        eq("MatchOrNode([MatchValueNode(ConstantNode(1)), MatchValueNode(ConstantNode(2))])")
    );
}

// type parameters and helper nodes

#[gtest]
fn param_spec_and_type_var_tuple_nodes() {
    let param_spec = ParamSpecNode {
        name: "P".to_string(),
        default_value: Some(boxed(name("int"))),
    };
    expect_that!(param_spec.to_string(), eq("ParamSpecNode(P)"));
    let tuple = TypeVarTupleNode {
        name: "Ts".to_string(),
        default_value: None,
    };
    expect_that!(tuple.to_string(), eq("TypeVarTupleNode(Ts)"));
}

#[gtest]
fn with_item_and_match_case_nodes() {
    let item = WithItemNode {
        context_expr: boxed(name("ctx")),
        optional_vars: Some(boxed(name("var"))),
    };
    expect_that!(
        item.to_string(),
        eq("WithItemNode(NameNode(ctx) as NameNode(var))")
    );
    let case = MatchCaseNode {
        pattern: value_pattern(1),
        guard: Some(boxed(boolean(true))),
        body: vec![pass()],
    };
    expect_that!(
        case.to_string(),
        eq("MatchCaseNode(pattern: MatchValueNode(ConstantNode(1)), guard: ConstantNode(true))")
    );
}

#[gtest]
fn to_string_representations() {
    let function = FunctionDefNode {
        name: "fn".to_string(),
        args: ArgumentsNode::default(),
        body: vec![pass()],
        decorator_list: vec![],
        returns: None,
        type_params: vec![],
    };
    expect_that!(
        function.to_string(),
        eq("FunctionDefNode(name: fn, args: ArgumentsNode(pos: [], defaults: []), body: 1)")
    );
    let class = ClassDefNode {
        name: "C".to_string(),
        bases: vec![],
        keywords: vec![],
        body: vec![pass()],
        decorator_list: vec![],
        type_params: vec![],
    };
    expect_that!(
        class.to_string(),
        eq("ClassDefNode(name: C, bases: [], body: 1)")
    );
    let return_node = ReturnNode {
        value: Some(boxed(int(1))),
    };
    expect_that!(return_node.to_string(), eq("ReturnNode(ConstantNode(1))"));
    let match_node = MatchNode {
        subject: boxed(name("x")),
        cases: vec![MatchCaseNode {
            pattern: MatchStarNode::default().into(),
            guard: None,
            body: vec![pass()],
        }],
    };
    expect_that!(
        match_node.to_string(),
        eq("MatchNode(subject: NameNode(x), cases: 1)")
    );
    let import = ImportNode {
        names: vec![AliasNode {
            name: "sys".to_string(),
            asname: None,
        }],
    };
    expect_that!(import.to_string(), eq("ImportNode([AliasNode(sys)])"));
    let statement = ExprStatementNode {
        value: boxed(name("x")),
    };
    expect_that!(statement.to_string(), eq("ExprStatementNode(NameNode(x))"));
    let sequence = MatchSequenceNode { patterns: vec![] };
    expect_that!(sequence.to_string(), eq("MatchSequenceNode([])"));
    let star = MatchStarNode {
        name: Some("rest".to_string()),
    };
    expect_that!(star.to_string(), eq("MatchStarNode(rest)"));
    let arg = ArgNode {
        arg: "x".to_string(),
        annotation: Some(boxed(name("int"))),
    };
    expect_that!(arg.to_string(), eq("ArgNode(x: NameNode(int))"));
    let handler = ExceptHandlerNode {
        r#type: Some(boxed(name("Exception"))),
        name: Some("e".to_string()),
        body: vec![pass()],
    };
    expect_that!(
        handler.to_string(),
        eq("ExceptHandlerNode(type: NameNode(Exception), as: e)")
    );
    let type_var = TypeVarParamNode {
        name: "T".to_string(),
        bound: None,
        default_value: None,
    };
    expect_that!(type_var.to_string(), eq("TypeVarParamNode(T)"));
}

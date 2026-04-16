use chumsky::prelude::*;
use crate::ast::*;

pub fn parser<'a>() -> impl Parser<'a, &'a str, Program, extra::Err<Rich<'a, char>>> {
    let ident = text::ascii::ident().padded();

    let string = just('"')
        .ignore_then(none_of('"').repeated().collect::<String>())
        .then_ignore(just('"'))
        .padded();

    let number = text::int(10)
        .to_slice()
        .try_map(|s: &str, span| {
            s.parse::<f64>().map_err(|e| {
                Rich::custom(span, format!("Invalid number: {}", e))
            })
        })
        .padded();

    let ty = choice((
        just("party").to(Type::Party),
        just("asset").to(Type::Asset),
        just("time").to(Type::Time),
        just("ratio").to(Type::Ratio),
        just("bool").to(Type::Bool),
        just("string").to(Type::String),
    )).padded();

    let typed_ident = ident.then_ignore(just(':')).then(ty.clone()).map(|(name, ty): (&str, Type)| TypedIdent {
        name: name.to_string(),
        ty,
    });

    let domain_decl = just("domain")
        .ignore_then(ident)
        .then_ignore(just(';'))
        .map(|name: &str| TopLevelDecl::Domain(name.to_string()));

    let role_decl = just("role")
        .ignore_then(ident)
        .then_ignore(just(';'))
        .map(|name: &str| TopLevelDecl::Role(RoleDecl { name: name.to_string() }));

    let state_decl = just("state")
        .ignore_then(ident)
        .then_ignore(just(';'))
        .map(|name: &str| TopLevelDecl::State(StateDecl { name: name.to_string() }));

    let service_decl = just("service")
        .ignore_then(ident)
        .then_ignore(just('{').padded())
        .then_ignore(just("timeout").padded())
        .then_ignore(just(':').padded())
        .then(number)
        .then_ignore(just("blocks").padded().or_not())
        .then_ignore(just(';').padded().or_not())
        .then_ignore(just('}').padded())
        .map(|(name, timeout): (&str, f64)| TopLevelDecl::Service(ServiceDecl { 
            name: name.to_string(), 
            timeout: timeout as u64 
        }));

    let ident_expr = ident.clone()
        .then(just('.').ignore_then(ident.clone()).repeated().collect::<Vec<_>>())
        .map(|(head, tail): (&str, Vec<&str>)| {
            if tail.is_empty() {
                head.to_string()
            } else {
                format!("{}.{}", head, tail.join("."))
            }
        });

    // Expression parser
    let mut expr = recursive(|expr| {
        let val = choice((
            number.then_ignore(just('%').padded()).map(|n| Expr::Percentage(n)),
            string.map(Expr::String),
            number.map(Expr::Number),
            ident_expr.clone().map(|s| Expr::Ident(s)),
        ));

        let atom = val.or(expr.clone().delimited_by(just('(').padded(), just(')').padded()));

        let op = |c| just(c).padded();
        
        // This is a simplified pratt-like parser for binary ops
        let product = atom.clone()
            .then(choice((
                op('*').to(BinaryOp::Mul),
                op('/').to(BinaryOp::Div),
            )).then(atom).repeated().collect::<Vec<_>>())
            .map(|(lhs, rhs)| {
                rhs.into_iter().fold(lhs, |acc, (op, rhs)| {
                    Expr::BinaryOp(Box::new(acc), op, Box::new(rhs))
                })
            });

        let sum = product.clone()
            .then(choice((
                op('+').to(BinaryOp::Add),
                op('-').to(BinaryOp::Sub),
            )).then(product).repeated().collect::<Vec<_>>())
            .map(|(lhs, rhs)| {
                rhs.into_iter().fold(lhs, |acc, (op, rhs)| {
                    Expr::BinaryOp(Box::new(acc), op, Box::new(rhs))
                })
            });

        let comparison = sum.clone()
            .then(choice((
                just("==").padded().to(BinaryOp::Eq),
                just("!=").padded().to(BinaryOp::Neq),
                just(">=").padded().to(BinaryOp::Gte),
                just("<=").padded().to(BinaryOp::Lte),
                just(">").padded().to(BinaryOp::Gt),
                just("<").padded().to(BinaryOp::Lt),
            )).then(sum).repeated().collect::<Vec<_>>())
            .map(|(lhs, rhs)| {
                rhs.into_iter().fold(lhs, |acc, (op, rhs)| {
                    Expr::BinaryOp(Box::new(acc), op, Box::new(rhs))
                })
            });

        comparison
    });

    let statement = recursive(|statement| {
        let assert_stmt = just("assert").padded()
            .ignore_then(just('(').padded())
            .ignore_then(expr.clone())
            .then_ignore(just(')').padded())
            .then_ignore(just(';').padded())
            .map(|condition| Statement::Assert { condition });

        let transfer_stmt = just("transfer").padded()
            .ignore_then(just('(').padded())
            .ignore_then(ident)
            .then_ignore(just(',').padded())
            .then(expr.clone())
            .then_ignore(just(')').padded())
            .then_ignore(just('.').padded())
            .then_ignore(just("from").padded())
            .then_ignore(just('(').padded())
            .then(ident_expr.clone())
            .then_ignore(just(')').padded())
            .then_ignore(just('.').padded())
            .then_ignore(just("to").padded())
            .then_ignore(just('(').padded())
            .then(ident_expr.clone())
            .then_ignore(just(')').padded())
            .then_ignore(just(';').padded())
            .map(|(((asset, amount), from), to): (((&str, Expr), String), String)| Statement::Transfer {
                asset: asset.to_string(),
                amount,
                from,
                to,
            });

        let swap_stmt = just("swap").padded()
            .ignore_then(just('(').padded())
            .ignore_then(ident)
            .then_ignore(just(')').padded())
            .then_ignore(just('.').padded())
            .then_ignore(just("for").padded())
            .then_ignore(just('(').padded())
            .then(ident_expr.clone())
            .then_ignore(just(')').padded())
            .then_ignore(just(';').padded())
            .map(|(asset, for_asset): (&str, String)| Statement::Swap {
                asset: asset.to_string(),
                for_asset
            });

        let service_req_stmt = ident.clone()
            .then_ignore(just('.').padded())
            .then_ignore(just("request").padded())
            .then_ignore(just('(').padded())
            .then(ident.clone())
            .then_ignore(just(',').padded())
            .then(expr.clone())
            .then_ignore(just(')').padded())
            .then_ignore(just('.').padded())
            .then_ignore(just("from").padded())
            .then_ignore(just('(').padded())
            .then(ident_expr.clone())
            .then_ignore(just(')').padded())
            .then_ignore(just(';').padded())
            .map(|(((service, asset), amount), from): (((&str, &str), Expr), String)| Statement::ServiceRequest {
                service: service.to_string(),
                asset: asset.to_string(),
                amount,
                from,
            });

        let vardecl_stmt = just("let").padded()
            .ignore_then(typed_ident.clone())
            .then(just('=').padded().ignore_then(expr.clone()).or_not())
            .then_ignore(just(';').padded())
            .map(|(ident, value)| Statement::VarDecl { ident, value });

        let block = statement.clone().repeated().collect::<Vec<_>>()
            .delimited_by(just('{').padded(), just('}').padded());

        let ifelse_stmt = just("if").padded()
            .ignore_then(just('(').padded())
            .ignore_then(expr.clone())
            .then_ignore(just(')').padded())
            .then(block.clone())
            .then(just("else").padded().ignore_then(block.clone()).or_not())
            .map(|((condition, if_body), else_body)| Statement::IfElse { condition, if_body, else_body });

        choice((
            ifelse_stmt,
            assert_stmt,
            transfer_stmt,
            swap_stmt,
            service_req_stmt,
            vardecl_stmt,
        )).padded()
    });

    let condition_decl = just("condition").padded()
        .ignore_then(ident)
        .then(
            just('(').padded()
            .ignore_then(typed_ident.clone().separated_by(just(',').padded()).collect::<Vec<_>>())
            .then_ignore(just(')').padded())
            .or_not()
            .map(|opt| opt.unwrap_or_default())
        )
        .then_ignore(just('{').padded())
        .then(statement.clone().repeated().collect::<Vec<_>>())
        .then_ignore(just('}').padded())
        .map(|((name, params), body): ((&str, Vec<TypedIdent>), Vec<Statement>)| {
            TopLevelDecl::Condition(Condition {
                name: name.to_string(),
                params,
                body,
            })
        });

        let from_clause = choice((
            ident.clone()
                .then_ignore(just('.').padded())
                .then_ignore(just("response").padded())
                .map(|s: &str| TransitionFrom::ServiceResponse(s.to_string())),
            ident.clone()
                .map(|s: &str| TransitionFrom::State(s.to_string())),
        ));

        let transition_decl = just("transition").padded()
            .ignore_then(ident)
            .then(
                just('(').padded()
                .ignore_then(typed_ident.clone().separated_by(just(',').padded()).collect::<Vec<_>>())
                .then_ignore(just(')').padded())
                .or_not()
                .map(|opt| opt.unwrap_or_default())
            )
            .then_ignore(just("from").padded())
            .then(from_clause)
            .then_ignore(just("to").padded())
            .then(ident)
            .then(just("restricted_to").padded().ignore_then(ident).or_not())
            .then(just("when").padded().ignore_then(ident).or_not())
            .then(just("reward").padded().ignore_then(expr.clone()).or_not())
            .then_ignore(just('{').padded())
            .then(statement.clone().repeated().collect::<Vec<_>>())
            .then_ignore(just('}').padded())
            .map(|(((((((name, params), from), to_state), restricted_to), when), reward), body): (((((((&str, Vec<TypedIdent>), TransitionFrom), &str), Option<&str>), Option<&str>), Option<Expr>), Vec<Statement>)| {
                TopLevelDecl::Transition(Transition {
                    name: name.to_string(),
                    from,
                    to_state: to_state.to_string(),
                    params,
                    restricted_to: restricted_to.map(String::from),
                    when: when.map(String::from),
                    reward,
                    body,
                })
            });

    let decl = choice((
        domain_decl,
        role_decl,
        state_decl,
        service_decl,
        condition_decl,
        transition_decl,
    )).padded();

    decl.repeated()
        .collect::<Vec<_>>()
        .map(|decls| Program { decls })
        .then_ignore(end())
}

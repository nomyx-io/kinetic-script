#[derive(Debug, Clone, PartialEq)]
pub enum Type {
    Party,
    Asset,
    Time,
    Ratio,
    Bool,
    String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TypedIdent {
    pub name: String,
    pub ty: Type,
}

#[derive(Debug, Clone, PartialEq)]
pub enum BinaryOp {
    Add,
    Sub,
    Mul,
    Div,
    Eq,
    Neq,
    Gt,
    Lt,
    Gte,
    Lte,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Ident(String),
    Number(f64), // For simplified ratio/time amounts initially
    Percentage(f64), // e.g., 15.5 for 15.5%
    String(String),
    Bool(bool),
    BinaryOp(Box<Expr>, BinaryOp, Box<Expr>),
    MethodCall(Box<Expr>, String, Vec<Expr>), // e.g. amount.from(A)
}

#[derive(Debug, Clone, PartialEq)]
pub enum Statement {
    Transfer { asset: String, amount: Expr, from: String, to: String },
    Swap { asset: String, for_asset: String },
    ServiceRequest { service: String, asset: String, amount: Expr, from: String },
    Assert { condition: Expr },
    VarDecl { ident: TypedIdent, value: Option<Expr> },
    IfElse { condition: Expr, if_body: Vec<Statement>, else_body: Option<Vec<Statement>> },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Condition {
    pub name: String,
    pub params: Vec<TypedIdent>,
    pub body: Vec<Statement>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TransitionFrom {
    State(String),
    ServiceResponse(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Transition {
    pub name: String,
    pub from: TransitionFrom,
    pub to_state: String,
    pub params: Vec<TypedIdent>,
    pub restricted_to: Option<String>,
    pub when: Option<String>, // Condition name
    pub reward: Option<Expr>,
    pub body: Vec<Statement>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StateDecl {
    pub name: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoleDecl {
    pub name: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ServiceDecl {
    pub name: String,
    pub timeout: u64, // blocks
}

#[derive(Debug, Clone, PartialEq)]
pub enum TopLevelDecl {
    Domain(String),
    Role(RoleDecl),
    State(StateDecl),
    Condition(Condition),
    Transition(Transition),
    Service(ServiceDecl),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Program {
    pub decls: Vec<TopLevelDecl>,
}

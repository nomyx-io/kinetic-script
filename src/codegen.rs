use crate::ast::*;

pub struct CodeGenerator {}

impl CodeGenerator {
    pub fn new() -> Self {
        Self {}
    }

    fn sol_type(ty: &Type) -> &'static str {
        match ty {
            Type::Party => "address",
            Type::Asset => "address",
            Type::Time => "uint256",
            Type::Ratio => "uint256",
            Type::Bool => "bool",
            Type::String => "string",
        }
    }

    fn sol_expr(expr: &Expr) -> String {
        match expr {
            Expr::Ident(s) => s.clone(),
            Expr::Number(n) => n.to_string(),
            Expr::Percentage(p) => format!("({} * 1e18 / 100)", p), // Scaled by WAD
            Expr::String(s) => format!("\"{}\"", s),
            Expr::Bool(b) => b.to_string(),
            Expr::BinaryOp(lhs, op, rhs) => {
                let lhs_str = Self::sol_expr(lhs);
                let rhs_str = Self::sol_expr(rhs);
                let op_str = match op {
                    BinaryOp::Add => "+",
                    BinaryOp::Sub => "-",
                    BinaryOp::Mul => "*",
                    BinaryOp::Div => "/",
                    BinaryOp::Eq => "==",
                    BinaryOp::Neq => "!=",
                    BinaryOp::Gt => ">",
                    BinaryOp::Lt => "<",
                    BinaryOp::Gte => ">=",
                    BinaryOp::Lte => "<=",
                };
                format!("({} {} {})", lhs_str, op_str, rhs_str)
            }
            Expr::MethodCall(obj, method, args) => {
                let obj_str = Self::sol_expr(obj);
                let args_str: Vec<_> = args.iter().map(Self::sol_expr).collect();
                format!("{}.{}({})", obj_str, method, args_str.join(", "))
            }
        }
    }

    fn generate_statement(stmt: &Statement) -> String {
        match stmt {
            Statement::Assert { condition } => {
                format!("        require({}, \"Assertion failed\");\n", Self::sol_expr(condition))
            }
            Statement::Transfer { asset, amount, from, to } => {
                let amount_str = Self::sol_expr(amount);
                // In a real implementation we would check if `from` is the contract itself
                // to use safeTransfer vs safeTransferFrom, but for now we simplify:
                format!("        IERC20({}).safeTransferFrom({}, {}, {});\n", 
                    asset, from, to, amount_str)
            }
            Statement::Swap { asset, for_asset } => {
                // Placeholder for dex routing
                format!("        // TODO: Swap {} for {}\n", asset, for_asset)
            }
            Statement::ServiceRequest { service, asset, amount, from } => {
                let amount_str = Self::sol_expr(amount);
                let svc_lower = service.to_lowercase();
                
                let mut out = String::new();
                // Transfer asset into contract escrow
                out.push_str(&format!("        IERC20({}).safeTransferFrom({}, address(this), {});\n", asset, from, amount_str));
                
                // Register request
                out.push_str(&format!("        uint256 reqId = {}_requestCount++;\n", svc_lower));
                out.push_str(&format!("        {}_requests[reqId] = {}Request({{\n", svc_lower, service));
                out.push_str(&format!("            expiresAt: block.number + {},\n", 100)); // TODO: use actual timeout from service
                out.push_str(&format!("            lockedAsset: {},\n", asset));
                out.push_str(&format!("            lockedAmount: {},\n", amount_str));
                out.push_str(&format!("            requester: {},\n", from));
                out.push_str("            active: true\n");
                out.push_str("        });\n");
                out.push_str(&format!("        emit {}Requested(reqId, {});\n", service, from));
                out
            }
            Statement::VarDecl { ident, value } => {
                let ty = Self::sol_type(&ident.ty);
                let val_str = match value {
                    Some(v) => format!(" = {}", Self::sol_expr(v)),
                    None => "".to_string(),
                };
                format!("        {} {}{};\n", ty, ident.name, val_str)
            }
            Statement::IfElse { condition, if_body, else_body } => {
                let mut out = String::new();
                out.push_str(&format!("        if ({}) {{\n", Self::sol_expr(condition)));
                for stmt in if_body {
                    out.push_str(&Self::generate_statement(stmt));
                }
                out.push_str("        }");
                
                if let Some(else_b) = else_body {
                    out.push_str(" else {\n");
                    for stmt in else_b {
                        out.push_str(&Self::generate_statement(stmt));
                    }
                    out.push_str("        }\n");
                } else {
                    out.push_str("\n");
                }
                out
            }
        }
    }

    pub fn generate(&self, program: &Program) -> String {
        let mut out = String::new();
        
        out.push_str("// SPDX-License-Identifier: MIT\n");
        out.push_str("pragma solidity ^0.8.20;\n\n");
        out.push_str("import \"@openzeppelin/contracts/access/AccessControl.sol\";\n");
        out.push_str("import \"@openzeppelin/contracts/token/ERC20/utils/SafeERC20.sol\";\n");
        out.push_str("import \"@openzeppelin/contracts/utils/ReentrancyGuard.sol\";\n\n");

        let mut domain_name = "KineticContract".to_string();
        for decl in &program.decls {
            if let TopLevelDecl::Domain(name) = decl {
                domain_name = name.clone();
            }
        }

        out.push_str(&format!("contract {} is AccessControl, ReentrancyGuard {{\n", domain_name));
        out.push_str("    using SafeERC20 for IERC20;\n\n");

        // Generate Role Hashes
        for decl in &program.decls {
            if let TopLevelDecl::Role(role) = decl {
                out.push_str(&format!("    bytes32 public constant {}_ROLE = keccak256(\"{}_ROLE\");\n", 
                    role.name.to_uppercase(), role.name.to_uppercase()));
            }
        }

        // Generate State Enum
        let states: Vec<_> = program.decls.iter().filter_map(|d| {
            if let TopLevelDecl::State(s) = d { Some(s.name.clone()) } else { None }
        }).collect();

        if !states.is_empty() {
            out.push_str("\n    enum State { ");
            out.push_str(&states.join(", "));
            out.push_str(" }\n");
            out.push_str("    State public currentState;\n\n");
        }

        // Generate Services (Escrow Mappings and Events)
        for decl in &program.decls {
            if let TopLevelDecl::Service(svc) = decl {
                let svc_lower = svc.name.to_lowercase();
                out.push_str(&format!("    // Service: {}\n", svc.name));
                out.push_str(&format!("    struct {}Request {{\n", svc.name));
                out.push_str("        uint256 expiresAt;\n");
                out.push_str("        address lockedAsset;\n");
                out.push_str("        uint256 lockedAmount;\n");
                out.push_str("        address requester;\n");
                out.push_str("        bool active;\n");
                out.push_str("    }\n");
                out.push_str(&format!("    mapping(uint256 => {}Request) public {}_requests;\n", svc.name, svc_lower));
                out.push_str(&format!("    uint256 public {}_requestCount;\n", svc_lower));
                out.push_str(&format!("    event {}Requested(uint256 indexed id, address requester);\n\n", svc.name));
            }
        }

        out.push_str("    constructor() {\n");
        out.push_str("        _grantRole(DEFAULT_ADMIN_ROLE, msg.sender);\n");
        if !states.is_empty() {
            out.push_str(&format!("        currentState = State.{};\n", states[0]));
        }
        out.push_str("    }\n\n");

        // Generate Automated Reclaim and Response Callbacks for Services
        for decl in &program.decls {
            if let TopLevelDecl::Service(svc) = decl {
                let svc_lower = svc.name.to_lowercase();
                
                // Reclaim Timeout Function
                out.push_str(&format!("    function reclaim_{}_timeout(uint256 reqId) external nonReentrant {{\n", svc_lower));
                out.push_str(&format!("        {}Request storage req = {}_requests[reqId];\n", svc.name, svc_lower));
                out.push_str("        require(req.active, \"Request inactive\");\n");
                out.push_str("        require(block.number >= req.expiresAt, \"Timeout not reached\");\n");
                out.push_str("        req.active = false;\n");
                out.push_str("        IERC20(req.lockedAsset).safeTransfer(req.requester, req.lockedAmount);\n");
                out.push_str("    }\n\n");

                // Response Callback Framework (Oracle / Off-chain agent calls this)
                out.push_str(&format!("    // Generic fallback response for {} if no specific async transition handles it\n", svc.name));
                out.push_str(&format!("    function {}_response_fallback(uint256 reqId) external nonReentrant ", svc_lower));
                out.push_str(&format!("onlyRole({}_ROLE) {{\n", svc.name.to_uppercase()));
                out.push_str(&format!("        {}Request storage req = {}_requests[reqId];\n", svc.name, svc_lower));
                out.push_str("        require(req.active, \"Request inactive\");\n");
                out.push_str("        req.active = false;\n");
                out.push_str("        // The asset is now unlocked inside the contract.\n");
                out.push_str("        IERC20(req.lockedAsset).safeTransfer(req.requester, req.lockedAmount); // Auto-return for PoC\n");
                out.push_str("    }\n\n");
            }
        }

        // Generate Conditions
        for decl in &program.decls {
            if let TopLevelDecl::Condition(c) = decl {
                let params: Vec<_> = c.params.iter().map(|p| format!("{} {}", Self::sol_type(&p.ty), p.name)).collect();
                out.push_str(&format!("    function {}({}) public view returns (bool) {{\n", c.name, params.join(", ")));
                for stmt in &c.body {
                    out.push_str(&Self::generate_statement(stmt));
                }
                out.push_str("        return true;\n");
                out.push_str("    }\n\n");
            }
        }

        // Generate Transitions
        for decl in &program.decls {
            if let TopLevelDecl::Transition(t) = decl {
                // If it's a ServiceResponse, we will integrate it into the `_response` callback
                // Note: For a robust implementation, the response function parameters should match the transition
                // For now, we will map normal transitions as `external`, and ServiceResponse transitions as the `_response` function itself.
                
                let params: Vec<_> = t.params.iter().map(|p| format!("{} {}", Self::sol_type(&p.ty), p.name)).collect();
                
                match &t.from {
                    TransitionFrom::State(from_state) => {
                        out.push_str(&format!("    function {}({}) external nonReentrant ", t.name, params.join(", ")));
                        
                        if let Some(role) = &t.restricted_to {
                            out.push_str(&format!("onlyRole({}_ROLE) ", role.to_uppercase()));
                        }
                        
                        out.push_str("{\n");
                        out.push_str(&format!("        require(currentState == State.{}, \"Invalid state\");\n", from_state));
                        
                        if let Some(cond) = &t.when {
                            let cond_args: Vec<_> = program.decls.iter().find_map(|d| {
                                if let TopLevelDecl::Condition(c) = d {
                                    if &c.name == cond {
                                        Some(c.params.iter().map(|p| p.name.clone()).collect::<Vec<_>>())
                                    } else { None }
                                } else { None }
                            }).unwrap_or_default();
                            out.push_str(&format!("        require({}({}), \"Condition failed\");\n", cond, cond_args.join(", ")));
                        }

                        for stmt in &t.body {
                            out.push_str(&Self::generate_statement(stmt));
                        }

                        out.push_str(&format!("        currentState = State.{};\n", t.to_state));
                        
                        if let Some(reward) = &t.reward {
                            out.push_str(&format!("        // Payout keeper reward\n"));
                            out.push_str(&format!("        payable(msg.sender).transfer({});\n", Self::sol_expr(reward)));
                        }

                        out.push_str("    }\n\n");
                    }
                    TransitionFrom::ServiceResponse(svc) => {
                        let svc_lower = svc.to_lowercase();
                        // Provide reqId in params along with user params
                        out.push_str(&format!("    function {}(uint256 reqId{}) external nonReentrant ", 
                            t.name, 
                            if params.is_empty() { String::new() } else { format!(", {}", params.join(", ")) }
                        ));
                        
                        if let Some(role) = &t.restricted_to {
                            out.push_str(&format!("onlyRole({}_ROLE) ", role.to_uppercase()));
                        } else {
                            out.push_str(&format!("onlyRole({}_ROLE) ", svc.to_uppercase())); // Default restrict to Service role
                        }
                        
                        out.push_str("{\n");
                        out.push_str(&format!("        {}Request storage req = {}_requests[reqId];\n", svc, svc_lower));
                        out.push_str("        require(req.active, \"Request inactive\");\n");
                        out.push_str("        req.active = false;\n");

                        if let Some(cond) = &t.when {
                            let cond_args: Vec<_> = program.decls.iter().find_map(|d| {
                                if let TopLevelDecl::Condition(c) = d {
                                    if &c.name == cond {
                                        Some(c.params.iter().map(|p| p.name.clone()).collect::<Vec<_>>())
                                    } else { None }
                                } else { None }
                            }).unwrap_or_default();
                            out.push_str(&format!("        require({}({}), \"Condition failed\");\n", cond, cond_args.join(", ")));
                        }

                        out.push_str("        // Asset is technically unlocked now. The logic below handles it.\n");
                        
                        // NOTE: If the user logic doesn't explicitly transfer the lockedAsset, it will just sit in the contract.
                        // A more complete linear type system would force them to move req.lockedAsset here.
                        for stmt in &t.body {
                            let stmt_sol = Self::generate_statement(stmt);
                            // Because the asset was moved to the contract during escrow, any `.from(...)` to `.to(...)` inside
                            // this response block should technically move it from `address(this)` if it's the escrowed asset.
                            // For this PoC, we will rewrite `safeTransferFrom(req.requester` to `safeTransfer` if it appears.
                            let fixed_stmt = stmt_sol.replace("IERC20(deposit).safeTransferFrom(req.requester, ", "IERC20(deposit).safeTransfer(");
                            out.push_str(&fixed_stmt);
                        }

                        out.push_str(&format!("        currentState = State.{};\n", t.to_state));
                        
                        if let Some(reward) = &t.reward {
                            out.push_str(&format!("        // Payout keeper reward\n"));
                            out.push_str(&format!("        payable(msg.sender).transfer({});\n", Self::sol_expr(reward)));
                        }

                        out.push_str("    }\n\n");
                    }
                }
            }
        }

        out.push_str("}\n");
        out
    }
}

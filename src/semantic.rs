use std::collections::{HashSet, HashMap};
use crate::ast::*;

#[derive(Debug, thiserror::Error)]
pub enum SemanticError {
    #[error("Undeclared state referenced: {0}")]
    UndeclaredState(String),
    #[error("Undeclared role referenced: {0}")]
    UndeclaredRole(String),
    #[error("Undeclared condition referenced: {0}")]
    UndeclaredCondition(String),
    #[error("Undeclared service referenced: {0}")]
    UndeclaredService(String),
    #[error("Undeclared variable referenced: {0}")]
    UndeclaredVariable(String),
    #[error("Resource used after move: {0}")]
    ResourceUsedAfterMove(String),
    #[error("Resource dropped without being consumed: {0}")]
    ResourceDropped(String),
}

#[derive(Clone, PartialEq)]
enum ResourceState {
    Unconsumed,
    Consumed,
}

pub struct SemanticAnalyzer {
    states: HashSet<String>,
    roles: HashSet<String>,
    conditions: HashSet<String>,
    services: HashSet<String>,
}

impl SemanticAnalyzer {
    pub fn new() -> Self {
        Self {
            states: HashSet::new(),
            roles: HashSet::new(),
            conditions: HashSet::new(),
            services: HashSet::new(),
        }
    }

    pub fn analyze(&mut self, program: &Program) -> Result<(), Vec<SemanticError>> {
        let mut errors = Vec::new();

        // First pass: collect declarations
        for decl in &program.decls {
            match decl {
                TopLevelDecl::State(s) => { self.states.insert(s.name.clone()); }
                TopLevelDecl::Role(r) => { self.roles.insert(r.name.clone()); }
                TopLevelDecl::Condition(c) => { self.conditions.insert(c.name.clone()); }
                TopLevelDecl::Service(s) => { self.services.insert(s.name.clone()); }
                _ => {}
            }
        }

        // Second pass: validate references and linear types
        for decl in &program.decls {
            match decl {
                TopLevelDecl::Transition(t) => {
                    match &t.from {
                        TransitionFrom::State(s) => {
                            if !self.states.contains(s) {
                                errors.push(SemanticError::UndeclaredState(s.clone()));
                            }
                        }
                        TransitionFrom::ServiceResponse(svc) => {
                            if !self.services.contains(svc) {
                                errors.push(SemanticError::UndeclaredService(svc.clone()));
                            }
                        }
                    }
                    if !self.states.contains(&t.to_state) {
                        errors.push(SemanticError::UndeclaredState(t.to_state.clone()));
                    }
                    if let Some(role) = &t.restricted_to {
                        if !self.roles.contains(role) {
                            errors.push(SemanticError::UndeclaredRole(role.clone()));
                        }
                    }
                    if let Some(cond) = &t.when {
                        if !self.conditions.contains(cond) {
                            errors.push(SemanticError::UndeclaredCondition(cond.clone()));
                        }
                    }
                    
                    self.check_block(&t.params, &t.body, &mut errors);
                }
                TopLevelDecl::Condition(c) => {
                    self.check_block(&c.params, &c.body, &mut errors);
                }
                _ => {}
            }
        }

        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }

    fn check_block(&self, params: &[TypedIdent], body: &[Statement], errors: &mut Vec<SemanticError>) {
        let mut tracked_resources: HashMap<String, ResourceState> = HashMap::new();
        let mut variables: HashSet<String> = HashSet::new();

        // Register params
        for param in params {
            variables.insert(param.name.clone());
            if param.ty == Type::Asset {
                tracked_resources.insert(param.name.clone(), ResourceState::Unconsumed);
            }
        }

        self.check_block_internal(params, body, &mut tracked_resources, &mut variables, errors);

        // End of block: check for dropped resources
        for (name, state) in tracked_resources {
            if state == ResourceState::Unconsumed {
                errors.push(SemanticError::ResourceDropped(name));
            }
        }
    }

    fn check_block_internal(&self, params: &[TypedIdent], body: &[Statement], tracked_resources: &mut HashMap<String, ResourceState>, variables: &mut HashSet<String>, errors: &mut Vec<SemanticError>) {
        // Scan statements
        for stmt in body {
            match stmt {
                Statement::VarDecl { ident, value: _ } => {
                    variables.insert(ident.name.clone());
                    if ident.ty == Type::Asset {
                        tracked_resources.insert(ident.name.clone(), ResourceState::Unconsumed);
                    }
                }
                Statement::Transfer { asset, amount: _, from: _, to: _ } => {
                    if !variables.contains(asset) {
                        errors.push(SemanticError::UndeclaredVariable(asset.clone()));
                    } else if let Some(state) = tracked_resources.get_mut(asset) {
                        if *state == ResourceState::Consumed {
                            errors.push(SemanticError::ResourceUsedAfterMove(asset.clone()));
                        } else {
                            *state = ResourceState::Consumed;
                        }
                    }
                }
                Statement::Swap { asset, for_asset: _ } => {
                    if !variables.contains(asset) {
                        errors.push(SemanticError::UndeclaredVariable(asset.clone()));
                    } else if let Some(state) = tracked_resources.get_mut(asset) {
                        if *state == ResourceState::Consumed {
                            errors.push(SemanticError::ResourceUsedAfterMove(asset.clone()));
                        } else {
                            *state = ResourceState::Consumed;
                        }
                    }
                }
                Statement::ServiceRequest { service, asset, amount: _, from: _ } => {
                    if !self.services.contains(service) {
                        errors.push(SemanticError::UndeclaredService(service.clone()));
                    }
                    if !variables.contains(asset) {
                        errors.push(SemanticError::UndeclaredVariable(asset.clone()));
                    } else if let Some(state) = tracked_resources.get_mut(asset) {
                        if *state == ResourceState::Consumed {
                            errors.push(SemanticError::ResourceUsedAfterMove(asset.clone()));
                        } else {
                            *state = ResourceState::Consumed;
                        }
                    }
                }
                Statement::Assert { condition: _ } => {
                    // Assuming assertions don't consume resources for now
                }
                Statement::IfElse { condition: _, if_body, else_body } => {
                    let mut if_errors = Vec::new();
                    let mut if_tracked = tracked_resources.clone();
                    self.check_block_internal(params, if_body, &mut if_tracked, &mut variables.clone(), &mut if_errors);
                    errors.extend(if_errors);

                    if let Some(else_b) = else_body {
                        let mut else_errors = Vec::new();
                        let mut else_tracked = tracked_resources.clone();
                        self.check_block_internal(params, else_b, &mut else_tracked, &mut variables.clone(), &mut else_errors);
                        errors.extend(else_errors);
                        
                        // Merge consumed states from branches. If it's consumed in both, it's consumed here.
                        for (key, state) in tracked_resources.iter_mut() {
                            if if_tracked.get(key) == Some(&ResourceState::Consumed) && else_tracked.get(key) == Some(&ResourceState::Consumed) {
                                *state = ResourceState::Consumed;
                            }
                        }
                    } else {
                        // If there is no else, we can't guarantee it's consumed. So it stays unconsumed.
                    }
                }
            }
        }
    }
}

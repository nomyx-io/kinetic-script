# Architecture Specification: Kinetic-DSL
**Type:** Source-to-Source Compiler (Transpiler)
**Target:** EVM / Solidity
**Host Language:** Rust

## 1. Abstract & Motivation
Kinetic-DSL is a strictly typed, declarative, and resource-oriented domain-specific language (DSL) designed for autonomous financial agreements, quantitative trading execution, and agentic orchestration. 

General-purpose languages like Solidity are imperative and Turing-complete, leading to subtle state-mutation bugs, reentrancy vulnerabilities, and unstructured access control. Kinetic resolves this by shifting the paradigm from imperative execution to state-machine transitions and linear resource management. The DSL is compiled via a Rust-based transpiler into highly optimized, mathematically bounded, and formally structured Solidity code.

## 2. Core Paradigms
* **Resource-Oriented Architecture (Linear Typing):** Financial positions and assets are treated as `resources`. The Rust compiler enforces linear typing—resources cannot be cloned, duplicated, or implicitly dropped. They must be explicitly created, moved, or burned, eliminating dangling state vulnerabilities.
* **Deterministic State Machines:** Contracts are modeled as explicit lifecycle phases (`states`) and valid `transitions` between them, rather than relying on custom modifiers and arbitrary reassignment.
* **First-Class Identity & Automation:** Identity (`registry`/`role`) and automation execution (`reward`, `condition`) are native primitives, enabling secure, agent-driven asynchronous execution without exposing the protocol to generalized MEV front-running.

## 3. Language Primitives & Syntax

### 3.1. Nouns (Entities & State)
The language abstracts away raw EVM types (`address`, `uint256`) in favor of domain-specific types:
* **`party`**: An actor in the system.
* **`asset`**: Native representation of tokens. The compiler abstracts fixed-point math and decimal scaling automatically.
* **`time` / `ratio`**: Built-in support for intervals (`30 days`) and percentages (`15.5%`).
* **`domain`**: The global bounding box. Defines EIP-712 namespaces, global configuration singletons, and cross-contract boundaries.

### 3.2. Verbs (Mutations & Logic)
Mutations are restricted to highly opinionated verbs that map safely to underlying Solidity macros:
* **`transfer(asset, amount).from(A).to(B)`**: Compiles to `SafeERC20.safeTransfer/safeTransferFrom` with built-in balance checks.
* **`swap(asset).for(target)`**: Native routing integration.
* **`assert(condition)`**: Translates to `require()` with auto-generated custom errors.

## 4. Autonomous Execution & Keeper Networks
Kinetic treats external execution as a foundational necessity for agentic trading systems. The language unifies the "probe" and the "actuator" into a single verifiable flow.

* **`condition` (The Probe):** Purely evaluative logic blocks restricted from mutating state. Compiled into gas-free public `view` functions.
* **`when` (The Guard):** Binds a `transition` to a `condition`. The transpiler automatically generates the EVM `require()` checks inside the state-mutating function to enforce the invariant on-chain.
* **`reward` (The Bounty):** Native keeper compensation. A transition can declare a `reward` (fixed or dynamically gas-pegged via `tx_cost`). The transpiler isolates the core logic, prevents reentrancy, and handles the `msg.sender` payout implicitly at the end of the execution block.

## 5. Identity & Access Control
To protect automated transitions from MEV and unauthorized execution, identity is managed at the compiler level.

* **`registry` / `role`**: Collections of addresses, either defined statically or mapped dynamically to external directory contracts.
* **`restricted_to`**: A guard clause applied to a `transition`. The Rust transpiler automatically inherits `OpenZeppelin/AccessControl`, generates the `bytes32` role hashes, and wraps the emitted Solidity function in `onlyRole` modifiers.

## 6. Asynchronous Compute (The `service` Primitive)
The EVM cannot directly access external compute. Kinetic introduces the `service` primitive to codify off-chain interactions (e.g., querying an off-chain risk engine or LLM orchestrator) while maintaining EVM state safety.

### 6.1. Implicit Escrow
When a `resource` is passed to a `service.request`, the Rust semantic analyzer triggers an automated escrow sequence:
1. The transpiler generates a hidden internal storage mapping.
2. The resource is extracted from active state and locked in the mapping, tied to a unique request ID. The request is emitted as an EVM Event.
3. The transpiler generates a restricted callback function (`from Service.response`). When called by the whitelisted off-chain agent, the resource is pulled from escrow and injected back into the execution memory.

### 6.2. Deadlock Prevention
To prevent resources from being permanently locked if an off-chain agent fails, all `service` requests natively require a Time-To-Live (TTL) parameter (e.g., `timeout: 100 blocks`). The transpiler automatically generates a public `reclaim_timeout` function to revert the escrowed resource to its original state if the TTL expires.

## 7. Transpiler Architecture (Rust)

The compilation pipeline strictly separates parsing, financial validation, and EVM generation:

1. **Frontend (Lexing/Parsing):** Utilizing parser combinators (e.g., `chumsky` or `pest`) to generate a robust Abstract Syntax Tree (AST) with world-class error recovery for the developer experience.
2. **Middle-end (Semantic Analysis):** The core Rust engine traverses the AST to enforce linear typing rules (preventing resource duplication/drops), validate state machine transitions, and verify fixed-point math boundaries.
3. **Backend (Solidity Emitter):** The AST is mapped to EVM strings. 
    * Injects `nonReentrant` on all state-mutating functions.
    * Implements `SafeERC20` and fixed-point math libraries.
    * Generates automated keeper interfaces (e.g., Chainlink `checkUpkeep()`).
    * Optionally exports TypeScript/Rust interface bindings for the off-chain agent swarm listening to `service` requests.
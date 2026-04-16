# Introduction & Paradigms

Kinetic-DSL translates declarative financial logic into imperative Solidity code. It was built with three primary paradigms in mind:

## 1. Resource-Oriented Architecture (Linear Typing)
In standard Solidity, an ERC20 balance is just a number inside a mapping. If you forget to subtract from that balance, you create an infinite money glitch. 

Kinetic introduces **Linear Typing** for the `asset` type.
* Assets must be explicitly tracked.
* If a transition block receives a `deposit: asset` parameter, the compiler tracks its lifecycle.
* If the block ends and the asset hasn't been `transfer`red, `swap`ped, or locked in a `service.request`, the compiler throws a **ResourceDropped** semantic error.
* If you try to consume the asset twice, the compiler throws a **ResourceUsedAfterMove** error.

## 2. Deterministic State Machines
Contracts are inherently state machines (e.g., Uninitialized -> Active -> Paused -> Closed), but Solidity developers usually implement this via custom modifiers and manual flag setting.

Kinetic elevates this to the language level.
You define valid `states` and `transitions`. The transpiler automatically generates the EVM `enum State { ... }` and strictly bounds every external function with `require(currentState == State.X)`.

## 3. First-Class Identity & Access Control
Identity (`role`) is a native primitive. The transpiler automatically integrates `OpenZeppelin/AccessControl`, computes `keccak256` role hashes, and wraps functions in `onlyRole(...)` modifiers when you use the `restricted_to` keyword on a transition.

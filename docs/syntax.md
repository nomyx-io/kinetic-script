# Syntax & Language Reference

## Top-Level Declarations

* **`domain`**: The global namespace/name of the smart contract (e.g., `domain Escrow;`).
* **`role`**: Defines an AccessControl role (e.g., `role ADMIN;`).
* **`state`**: Defines a node in the state machine (e.g., `state PENDING;`).

## Types

* **`party`**: Represents an EVM `address` of a user or contract.
* **`asset`**: Represents an ERC20 `address`. Protected by the linear typing engine.
* **`time`**: Integer representing blocks or timestamps.
* **`ratio`**: Fixed-point math integer. Can be declared natively using percentages (e.g., `50%`), which the transpiler scales automatically to 18-decimal `WAD` format (`50 * 1e18 / 100`).

## Verbs (Statements)

Kinetic restricts state-mutation to highly opinionated verbs.

### `transfer`
Moves an asset between parties.
```kinetic
transfer(asset_name, amount).from(sender).to(receiver);
```
*Compiles to: `SafeERC20.safeTransferFrom` or `safeTransfer`.*

### `assert`
Evaluates a mathematical or logical condition.
```kinetic
assert(price > 100);
```
*Compiles to: `require(price > 100, "Assertion failed");`*

## Control Flow & Math

Kinetic supports standard branching and mathematical operations.

```kinetic
if (amount >= 50%) {
    transfer(token, 100).from(buyer).to(seller);
} else {
    transfer(token, 50).from(buyer).to(seller);
}
```

*Note: The linear typing engine tracks resources across branches. If `token` is consumed in the `if` block, it MUST also be consumed in the `else` block.*

## Conditions

Reusable logic blocks that do not mutate state. They evaluate to boolean conditions.

```kinetic
condition is_valid(price: ratio, minimum: ratio) {
    assert(price >= minimum);
}
```
*Compiles to public `view` functions.*

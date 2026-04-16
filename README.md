# Kinetic-DSL

Kinetic-DSL is a strictly typed, declarative, and resource-oriented domain-specific language (DSL) designed for autonomous financial agreements, quantitative trading execution, and agentic orchestration. 

It compiles directly into highly-optimized, secure Solidity code.

## Why Kinetic?

General-purpose smart contract languages like Solidity are imperative and Turing-complete, which often leads to subtle state-mutation bugs, reentrancy vulnerabilities, and unstructured access control. 

Kinetic shifts the paradigm:
* **Resource-Oriented (Linear Typing)**: Financial positions and assets are treated as `resources`. The compiler enforces that assets cannot be cloned, duplicated, or implicitly dropped. 
* **Deterministic State Machines**: Contracts are explicitly modeled as lifecycle phases (`states`) and valid `transitions` between them.
* **Agentic Primitives (`service`)**: Native support for off-chain execution, automated escrows, and asynchronous callbacks for AI/agent integration.

## Quick Start

### Installation

Ensure you have [Rust](https://www.rust-lang.org/tools/install) installed.

```bash
git clone <this-repo>
cd kinetic-script
cargo build --release
```

### Usage

Compile a Kinetic file into a Solidity contract:

```bash
cargo run -- compile example.kin -o Escrow.sol
```

## Example: Agentic Escrow

```kinetic
domain Escrow;

role ADMIN;
role ORACLE;

state PENDING;
state ESCROWED;
state COMPLETED;

service Oracle {
    timeout: 100 blocks;
}

condition is_valid_price(price: ratio, minimum: ratio) {
    assert(price >= minimum);
    assert(price != 0);
}

// Synchronous Transition with Escrow Request
transition initiate(deposit: asset, buyer: party, seller: party, is_urgent: ratio) 
from PENDING to ESCROWED 
restricted_to ADMIN {
    if (is_urgent > 50%) {
        Oracle.request(deposit, 200).from(buyer);
    } else {
        Oracle.request(deposit, 100).from(buyer);
    }
}

// Asynchronous Transition from Service Callback
transition resolve_oracle(deposit: asset, seller: party)
from Oracle.response to COMPLETED {
    transfer(deposit, 100).from(req.requester).to(seller);
}
```

## Documentation

* [Introduction & Paradigms](docs/introduction.md)
* [Syntax & Language Reference](docs/syntax.md)
* [Agentic Services & Asynchrony](docs/services.md)

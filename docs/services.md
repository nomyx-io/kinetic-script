# Agentic Services & Asynchrony

The EVM cannot natively "wait" for an external API or AI Agent to return data. Developers typically solve this with complex callback patterns (like Chainlink VRF) that are difficult to secure.

Kinetic introduces the `service` primitive to codify off-chain interactions safely.

## Declaring a Service

```kinetic
service Oracle {
    timeout: 100 blocks;
}
```

When you define a service, the compiler automatically generates:
1. An internal EVM `struct OracleRequest` mapping.
2. A `OracleRequested(uint256 reqId)` event for off-chain listeners.
3. A `reclaim_oracle_timeout` function to prevent deadlocks if the off-chain agent never responds.

## Service Requests (Escrow)

You can lock an asset into a service request from within a transition:

```kinetic
transition initiate(deposit: asset, buyer: party) 
from PENDING to ESCROWED {
    Oracle.request(deposit, 100).from(buyer);
}
```

*What happens under the hood:*
The transpiler emits Solidity that pulls `100` of `deposit` from `buyer` into `address(this)`. It binds these funds to an auto-incrementing `reqId` in the `oracle_requests` mapping and emits the event.

## Asynchronous Transitions (Response)

Instead of a standard `from STATE_A to STATE_B`, transitions can be bound to the completion of a service:

```kinetic
transition resolve_oracle(deposit: asset, seller: party)
from Oracle.response to COMPLETED {
    transfer(deposit, 100).from(req.requester).to(seller);
}
```

*What happens under the hood:*
The transpiler creates a function `resolve_oracle(uint256 reqId, ...)` restricted by default to the `ORACLE_ROLE`. When called, it validates the request is active, deactivates it to prevent replay attacks, and seamlessly unlocks the escrowed asset so the internal `transfer` verb can distribute it to the final `seller`.

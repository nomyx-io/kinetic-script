// SPDX-License-Identifier: MIT
pragma solidity ^0.8.20;

import "@openzeppelin/contracts/access/AccessControl.sol";
import "@openzeppelin/contracts/token/ERC20/utils/SafeERC20.sol";
import "@openzeppelin/contracts/utils/ReentrancyGuard.sol";

contract Escrow is AccessControl, ReentrancyGuard {
    using SafeERC20 for IERC20;

    bytes32 public constant ADMIN_ROLE = keccak256("ADMIN_ROLE");
    bytes32 public constant ORACLE_ROLE = keccak256("ORACLE_ROLE");

    enum State { PENDING, ESCROWED, COMPLETED }
    State public currentState;

    // Service: Oracle
    struct OracleRequest {
        uint256 expiresAt;
        address lockedAsset;
        uint256 lockedAmount;
        address requester;
        bool active;
    }
    mapping(uint256 => OracleRequest) public oracle_requests;
    uint256 public oracle_requestCount;
    event OracleRequested(uint256 indexed id, address requester);

    constructor() {
        _grantRole(DEFAULT_ADMIN_ROLE, msg.sender);
        currentState = State.PENDING;
    }

    function reclaim_oracle_timeout(uint256 reqId) external nonReentrant {
        OracleRequest storage req = oracle_requests[reqId];
        require(req.active, "Request inactive");
        require(block.number >= req.expiresAt, "Timeout not reached");
        req.active = false;
        IERC20(req.lockedAsset).safeTransfer(req.requester, req.lockedAmount);
    }

    // Generic fallback response for Oracle if no specific async transition handles it
    function oracle_response_fallback(uint256 reqId) external nonReentrant onlyRole(ORACLE_ROLE) {
        OracleRequest storage req = oracle_requests[reqId];
        require(req.active, "Request inactive");
        req.active = false;
        // The asset is now unlocked inside the contract.
        IERC20(req.lockedAsset).safeTransfer(req.requester, req.lockedAmount); // Auto-return for PoC
    }

    function is_valid_price(uint256 price, uint256 minimum) public view returns (bool) {
        require((price >= minimum), "Assertion failed");
        require((price != 0), "Assertion failed");
        return true;
    }

    function initiate(address deposit, address buyer, address seller, uint256 is_urgent) external nonReentrant onlyRole(ADMIN_ROLE) {
        require(currentState == State.PENDING, "Invalid state");
        if ((is_urgent > (50 * 1e18 / 100))) {
        IERC20(deposit).safeTransferFrom(buyer, address(this), 200);
        uint256 reqId = oracle_requestCount++;
        oracle_requests[reqId] = OracleRequest({
            expiresAt: block.number + 100,
            lockedAsset: deposit,
            lockedAmount: 200,
            requester: buyer,
            active: true
        });
        emit OracleRequested(reqId, buyer);
        } else {
        IERC20(deposit).safeTransferFrom(buyer, address(this), 100);
        uint256 reqId = oracle_requestCount++;
        oracle_requests[reqId] = OracleRequest({
            expiresAt: block.number + 100,
            lockedAsset: deposit,
            lockedAmount: 100,
            requester: buyer,
            active: true
        });
        emit OracleRequested(reqId, buyer);
        }
        currentState = State.ESCROWED;
    }

    function resolve_oracle(uint256 reqId, address deposit, address seller) external nonReentrant onlyRole(ORACLE_ROLE) {
        OracleRequest storage req = oracle_requests[reqId];
        require(req.active, "Request inactive");
        req.active = false;
        // Asset is technically unlocked now. The logic below handles it.
        IERC20(deposit).safeTransfer(seller, 100);
        currentState = State.COMPLETED;
    }

}

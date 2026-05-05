# ZKStellarArena - Smart Contracts

![Stellar](https://img.shields.io/badge/Stellar-Soroban-blue)
![Rust](https://img.shields.io/badge/Rust-1.70+-orange)
![License](https://img.shields.io/badge/License-MIT-green)

## Overview

ZKStellarArena is a premium decentralized gaming platform on Stellar Soroban featuring:

- **Agent NFTs** - Mint, upgrade, and trade unique AI agents
- **ZK-Proof Battles** - Privacy-preserving battle verification
- **Tournament System** - Compete for prize pools
- **Reward Distribution** - Earn tokens for winning

## Contract Functions

| Category | Function | Description |
|----------|----------|-------------|
| Agent | `mint_agent()` | Create new AI agent NFT |
| Agent | `upgrade_agent()` | Improve agent stats |
| Battle | `create_battle()` | Challenge another agent |
| Battle | `submit_zk_proof()` | Verify and complete battle |
| Tournament | `create_tournament()` | New competition |
| Tournament | `register_for_tournament()` | Join tournament |
| Rewards | `claim_rewards()` | Withdraw earned tokens |

## Deployment

```bash
cargo build --target wasm32-unknown-unknown --release
stellar contract deploy --wasm target/wasm32-unknown-unknown/release/zkarena_contract.wasm --network testnet
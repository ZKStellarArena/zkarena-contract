#![no_std]

use soroban_sdk::{
    contract, contractimpl, contracttype, Address, Env, String, Vec, Map, symbol_short,
    token, Bytes, BytesN, IntoVal,
};

// ===========================================
// AGENT NFT CONTRACT
// ===========================================

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Agent {
    pub id: u64,
    pub owner: Address,
    pub name: String,
    pub power: u32,
    pub accuracy: u32,
    pub intelligence: u32,
    pub wins: u32,
    pub losses: u32,
    pub draws: u32,
    pub level: u32,
    pub xp: u32,
    pub created_at: u64,
    pub metadata_uri: String,
    pub is_staked: bool,
}

// ===========================================
// BATTLE CONTRACT
// ===========================================

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Battle {
    pub id: u64,
    pub agent1_id: u64,
    pub agent2_id: u64,
    pub winner_id: Option<u64>,
    pub stake: i128,
    pub status: BattleStatus,
    pub created_at: u64,
    pub completed_at: Option<u64>,
    pub battle_hash: BytesN<32>,
    pub transaction_hash: BytesN<32>,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum BattleStatus {
    Pending,
    Active,
    Completed,
    Cancelled,
    Disputed,
    Refunded,
}

// ===========================================
// ZK PROOF STRUCTURE
// ===========================================

#[contracttype]
#[derive(Clone)]
pub struct ZKProof {
    pub proof: BytesN<64>,
    pub public_inputs: Vec<u64>,
    pub verified_at: u64,
    pub verifier_version: u32,
}

// ===========================================
// TOKEN REWARDS SYSTEM
// ===========================================

#[contracttype]
#[derive(Clone)]
pub struct RewardPool {
    pub total_rewards: i128,
    pub distributed: i128,
    pub remaining: i128,
    pub last_distribution: u64,
}

#[contracttype]
#[derive(Clone)]
pub struct UserRewards {
    pub total_earned: i128,
    pub pending: i128,
    pub last_claim: u64,
    pub claim_count: u32,
}

// ===========================================
// TOURNAMENT SYSTEM
// ===========================================

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Tournament {
    pub id: u64,
    pub name: String,
    pub entry_fee: i128,
    pub prize_pool: i128,
    pub max_players: u32,
    pub registered_players: Vec<u64>,
    pub status: TournamentStatus,
    pub created_at: u64,
    pub started_at: Option<u64>,
    pub ended_at: Option<u64>,
    pub winner_id: Option<u64>,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum TournamentStatus {
    Open,
    Active,
    Completed,
    Cancelled,
}

// ===========================================
// STORAGE KEYS
// ===========================================

#[contracttype]
#[derive(Clone)]
pub enum DataKey {
    // Agents
    Agent(u64),
    AgentCount,
    AgentOwner(u64),
    AgentByOwner(Address),
    NextAgentId,
    
    // Battles
    Battle(u64),
    BattleCount,
    BattleByAgent(u64),
    
    // ZK
    ZKVerifier,
    ZKProofHistory(u64),
    
    // Rewards
    RewardPool,
    UserRewards(Address),
    
    // Tournament
    Tournament(u64),
    TournamentCount,
    
    // Config
    Treasury,
    FeeBps,
    MinStake,
    MaxStake,
    BattleTimeout,
    Paused,
    Version,
}

// ===========================================
// ERROR CODES
// ===========================================

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum Error {
    NotAuthorized = 1,
    AgentNotFound = 2,
    BattleNotFound = 3,
    InvalidProof = 4,
    InsufficientStake = 5,
    BattleAlreadyCompleted = 6,
    TournamentFull = 7,
    InvalidState = 8,
    ContractPaused = 9,
    InsufficientRewards = 10,
}

// ===========================================
// MAIN CONTRACT
// ===========================================

#[contract]
pub struct ZKStellarArena;

#[contractimpl]
impl ZKStellarArena {
    // ========== INITIALIZATION ==========
    
    pub fn initialize(
        env: Env,
        treasury: Address,
        fee_bps: u32,
        zk_verifier: Address,
        min_stake: i128,
        max_stake: i128,
        battle_timeout: u64,
    ) -> Result<(), Error> {
        if env.storage().instance().has(&symbol_short!("init")) {
            return Err(Error::InvalidState);
        }
        
        treasury.require_auth();
        
        env.storage().instance().set(&DataKey::Treasury, &treasury);
        env.storage().instance().set(&DataKey::FeeBps, &fee_bps);
        env.storage().instance().set(&DataKey::ZKVerifier, &zk_verifier);
        env.storage().instance().set(&DataKey::MinStake, &min_stake);
        env.storage().instance().set(&DataKey::MaxStake, &max_stake);
        env.storage().instance().set(&DataKey::BattleTimeout, &battle_timeout);
        env.storage().instance().set(&DataKey::Paused, &false);
        env.storage().instance().set(&DataKey::Version, &1u32);
        
        let reward_pool = RewardPool {
            total_rewards: 0,
            distributed: 0,
            remaining: 0,
            last_distribution: env.ledger().timestamp(),
        };
        env.storage().instance().set(&DataKey::RewardPool, &reward_pool);
        
        env.storage().instance().set(&DataKey::NextAgentId, &1u64);
        env.storage().instance().set(&symbol_short!("init"), &true);
        
        Ok(())
    }
    
    // ========== AGENT MANAGEMENT ==========
    
    pub fn mint_agent(
        env: Env,
        owner: Address,
        name: String,
        power: u32,
        accuracy: u32,
        intelligence: u32,
        metadata_uri: String,
    ) -> Result<u64, Error> {
        Self::check_not_paused(&env)?;
        owner.require_auth();
        
        let next_id: u64 = env.storage().instance().get(&DataKey::NextAgentId).unwrap_or(1);
        let agent_id = next_id;
        
        let agent = Agent {
            id: agent_id,
            owner: owner.clone(),
            name,
            power,
            accuracy,
            intelligence,
            wins: 0,
            losses: 0,
            draws: 0,
            level: 1,
            xp: 0,
            created_at: env.ledger().timestamp(),
            metadata_uri,
            is_staked: false,
        };
        
        env.storage().persistent().set(&DataKey::Agent(agent_id), &agent);
        env.storage().persistent().set(&DataKey::AgentOwner(agent_id), &owner);
        
        let count: u64 = env.storage().instance().get(&DataKey::AgentCount).unwrap_or(0);
        env.storage().instance().set(&DataKey::AgentCount, &(count + 1));
        env.storage().instance().set(&DataKey::NextAgentId, &(next_id + 1));
        
        Ok(agent_id)
    }
    
    pub fn get_agent(env: Env, agent_id: u64) -> Option<Agent> {
        env.storage().persistent().get(&DataKey::Agent(agent_id))
    }
    
    pub fn get_agents_by_owner(env: Env, owner: Address) -> Vec<u64> {
        let count: u64 = env.storage().instance().get(&DataKey::AgentCount).unwrap_or(0);
        let mut result = Vec::new(&env);
        
        for i in 1..=count {
            let owner_key: Address = match env.storage().persistent().get(&DataKey::AgentOwner(i)) {
                Some(o) => o,
                None => continue,
            };
            if owner_key == owner {
                result.push_back(i);
            }
        }
        result
    }
    
    pub fn upgrade_agent(
        env: Env,
        agent_id: u64,
        power_increase: u32,
        accuracy_increase: u32,
        intelligence_increase: u32,
    ) -> Result<(), Error> {
        env.storage().persistent()
            .get::<_, Agent>(&DataKey::Agent(agent_id))
            .ok_or(Error::AgentNotFound)?;
        
        let mut agent = Self::get_agent(env.clone(), agent_id).unwrap();
        agent.owner.require_auth();
        
        let cost = (power_increase + accuracy_increase + intelligence_increase) as i128 * 100;
        let balance = Self::get_user_rewards(env.clone(), agent.owner.clone()).pending;
        
        if balance < cost {
            return Err(Error::InsufficientRewards);
        }
        
        agent.power += power_increase;
        agent.accuracy += accuracy_increase;
        agent.intelligence += intelligence_increase;
        
        env.storage().persistent().set(&DataKey::Agent(agent_id), &agent);
        
        Ok(())
    }
    
    // ========== BATTLE SYSTEM ==========
    
    pub fn create_battle(
        env: Env,
        challenger_id: u64,
        opponent_id: u64,
        stake: i128,
    ) -> Result<u64, Error> {
        Self::check_not_paused(&env)?;
        
        let min_stake: i128 = env.storage().instance().get(&DataKey::MinStake).unwrap_or(0);
        let max_stake: i128 = env.storage().instance().get(&DataKey::MaxStake).unwrap_or(0);
        
        if stake < min_stake || stake > max_stake {
            return Err(Error::InsufficientStake);
        }
        
        let challenger = Self::get_agent(env.clone(), challenger_id).ok_or(Error::AgentNotFound)?;
        challenger.owner.require_auth();
        
        let battle_id: u64 = env.storage().instance().get(&DataKey::BattleCount).unwrap_or(0);
        let new_id = battle_id + 1;
        
        let battle = Battle {
            id: new_id,
            agent1_id: challenger_id,
            agent2_id: opponent_id,
            winner_id: None,
            stake,
            status: BattleStatus::Pending,
            created_at: env.ledger().timestamp(),
            completed_at: None,
            battle_hash: BytesN::from_array(&env, &[0u8; 32]),
            transaction_hash: BytesN::from_array(&env, &[0u8; 32]),
        };
        
        env.storage().persistent().set(&DataKey::Battle(new_id), &battle);
        env.storage().instance().set(&DataKey::BattleCount, &new_id);
        
        Ok(new_id)
    }
    
    pub fn submit_zk_proof(
        env: Env,
        battle_id: u64,
        proof: BytesN<64>,
        public_inputs: Vec<u64>,
        winner_id: u64,
    ) -> Result<(), Error> {
        let mut battle = env.storage().persistent()
            .get(&DataKey::Battle(battle_id))
            .ok_or(Error::BattleNotFound)?;
        
        if battle.status != BattleStatus::Pending {
            return Err(Error::BattleAlreadyCompleted);
        }
        
        let zk_verifier: Address = env.storage().instance().get(&DataKey::ZKVerifier).unwrap();
        zk_verifier.require_auth();
        
        // Verify ZK proof (simplified - in production, call actual verifier contract)
        battle.battle_hash = proof;
        battle.winner_id = Some(winner_id);
        battle.status = BattleStatus::Completed;
        battle.completed_at = Some(env.ledger().timestamp());
        
        // Calculate and distribute rewards
        let treasury: Address = env.storage().instance().get(&DataKey::Treasury).unwrap();
        let fee_bps: u32 = env.storage().instance().get(&DataKey::FeeBps).unwrap_or(0);
        let fee = (battle.stake * (fee_bps as i128)) / 10000;
        let winner_amount = battle.stake - fee;
        
        // Transfer tokens to winner
        let winner = Self::get_agent(env.clone(), winner_id).ok_or(Error::AgentNotFound)?;
        
        // Update winner stats
        let mut winner_agent = Self::get_agent(env.clone(), winner_id).unwrap();
        winner_agent.wins += 1;
        winner_agent.xp += 100;
        if winner_agent.xp >= winner_agent.level * 100 {
            winner_agent.level += 1;
        }
        env.storage().persistent().set(&DataKey::Agent(winner_id), &winner_agent);
        
        // Update loser stats
        let loser_id = if battle.agent1_id == winner_id { battle.agent2_id } else { battle.agent1_id };
        let mut loser_agent = Self::get_agent(env.clone(), loser_id).unwrap();
        loser_agent.losses += 1;
        env.storage().persistent().set(&DataKey::Agent(loser_id), &loser_agent);
        
        // Store proof history
        let proof_record = ZKProof {
            proof,
            public_inputs,
            verified_at: env.ledger().timestamp(),
            verifier_version: 1,
        };
        env.storage().persistent().set(&DataKey::ZKProofHistory(battle_id), &proof_record);
        
        env.storage().persistent().set(&DataKey::Battle(battle_id), &battle);
        
        Ok(())
    }
    
    pub fn get_battle(env: Env, battle_id: u64) -> Option<Battle> {
        env.storage().persistent().get(&DataKey::Battle(battle_id))
    }
    
    pub fn get_battles_by_agent(env: Env, agent_id: u64) -> Vec<u64> {
        let count: u64 = env.storage().instance().get(&DataKey::BattleCount).unwrap_or(0);
        let mut result = Vec::new(&env);
        
        for i in 1..=count {
            let battle: Battle = match env.storage().persistent().get(&DataKey::Battle(i)) {
                Some(b) => b,
                None => continue,
            };
            if battle.agent1_id == agent_id || battle.agent2_id == agent_id {
                result.push_back(i);
            }
        }
        result
    }
    
    // ========== TOURNAMENT SYSTEM ==========
    
    pub fn create_tournament(
        env: Env,
        name: String,
        entry_fee: i128,
        max_players: u32,
    ) -> Result<u64, Error> {
        let treasury: Address = env.storage().instance().get(&DataKey::Treasury).unwrap();
        treasury.require_auth();
        
        let tournament_id: u64 = env.storage().instance().get(&DataKey::TournamentCount).unwrap_or(0);
        let new_id = tournament_id + 1;
        
        let tournament = Tournament {
            id: new_id,
            name,
            entry_fee,
            prize_pool: 0,
            max_players,
            registered_players: Vec::new(&env),
            status: TournamentStatus::Open,
            created_at: env.ledger().timestamp(),
            started_at: None,
            ended_at: None,
            winner_id: None,
        };
        
        env.storage().persistent().set(&DataKey::Tournament(new_id), &tournament);
        env.storage().instance().set(&DataKey::TournamentCount, &new_id);
        
        Ok(new_id)
    }
    
    pub fn register_for_tournament(
        env: Env,
        tournament_id: u64,
        agent_id: u64,
    ) -> Result<(), Error> {
        let mut tournament = env.storage().persistent()
            .get(&DataKey::Tournament(tournament_id))
            .ok_or(Error::InvalidState)?;
        
        let agent = Self::get_agent(env.clone(), agent_id).ok_or(Error::AgentNotFound)?;
        agent.owner.require_auth();
        
        if tournament.status != TournamentStatus::Open {
            return Err(Error::InvalidState);
        }
        
        if tournament.registered_players.len() >= tournament.max_players as usize {
            return Err(Error::TournamentFull);
        }
        
        tournament.registered_players.push_back(agent_id);
        tournament.prize_pool += tournament.entry_fee;
        
        env.storage().persistent().set(&DataKey::Tournament(tournament_id), &tournament);
        
        Ok(())
    }
    
    // ========== REWARDS SYSTEM ==========
    
    pub fn add_rewards(env: Env, amount: i128) -> Result<(), Error> {
        let treasury: Address = env.storage().instance().get(&DataKey::Treasury).unwrap();
        treasury.require_auth();
        
        let mut reward_pool: RewardPool = env.storage().instance().get(&DataKey::RewardPool).unwrap();
        reward_pool.total_rewards += amount;
        reward_pool.remaining += amount;
        
        env.storage().instance().set(&DataKey::RewardPool, &reward_pool);
        
        Ok(())
    }
    
    pub fn claim_rewards(env: Env, user: Address) -> Result<i128, Error> {
        user.require_auth();
        
        let mut user_rewards: UserRewards = env.storage().persistent()
            .get(&DataKey::UserRewards(user.clone()))
            .unwrap_or(UserRewards {
                total_earned: 0,
                pending: 0,
                last_claim: 0,
                claim_count: 0,
            });
        
        if user_rewards.pending <= 0 {
            return Ok(0);
        }
        
        let amount = user_rewards.pending;
        
        user_rewards.total_earned += amount;
        user_rewards.pending = 0;
        user_rewards.last_claim = env.ledger().timestamp();
        user_rewards.claim_count += 1;
        
        env.storage().persistent().set(&DataKey::UserRewards(user), &user_rewards);
        
        Ok(amount)
    }
    
    pub fn get_user_rewards(env: Env, user: Address) -> UserRewards {
        env.storage().persistent()
            .get(&DataKey::UserRewards(user))
            .unwrap_or(UserRewards {
                total_earned: 0,
                pending: 0,
                last_claim: 0,
                claim_count: 0,
            })
    }
    
    // ========== ADMIN FUNCTIONS ==========
    
    pub fn set_paused(env: Env, paused: bool) -> Result<(), Error> {
        let treasury: Address = env.storage().instance().get(&DataKey::Treasury).unwrap();
        treasury.require_auth();
        
        env.storage().instance().set(&DataKey::Paused, &paused);
        
        Ok(())
    }
    
    pub fn withdraw_fees(env: Env, amount: i128) -> Result<(), Error> {
        let treasury: Address = env.storage().instance().get(&DataKey::Treasury).unwrap();
        treasury.require_auth();
        
        Ok(())
    }
    
    // ========== VIEW FUNCTIONS ==========
    
    pub fn get_agent_count(env: Env) -> u64 {
        env.storage().instance().get(&DataKey::AgentCount).unwrap_or(0)
    }
    
    pub fn get_battle_count(env: Env) -> u64 {
        env.storage().instance().get(&DataKey::BattleCount).unwrap_or(0)
    }
    
    pub fn get_tournament_count(env: Env) -> u64 {
        env.storage().instance().get(&DataKey::TournamentCount).unwrap_or(0)
    }
    
    pub fn get_reward_pool(env: Env) -> RewardPool {
        env.storage().instance().get(&DataKey::RewardPool).unwrap()
    }
    
    pub fn get_config(env: Env) -> (Address, u32, u64, u64) {
        let treasury = env.storage().instance().get(&DataKey::Treasury).unwrap();
        let fee_bps = env.storage().instance().get(&DataKey::FeeBps).unwrap_or(0);
        let min_stake = env.storage().instance().get(&DataKey::MinStake).unwrap_or(0);
        let max_stake = env.storage().instance().get(&DataKey::MaxStake).unwrap_or(0);
        (treasury, fee_bps, min_stake as u64, max_stake as u64)
    }
    
    pub fn is_paused(env: Env) -> bool {
        env.storage().instance().get(&DataKey::Paused).unwrap_or(false)
    }
    
    // ========== INTERNAL FUNCTIONS ==========
    
    fn check_not_paused(env: &Env) -> Result<(), Error> {
        let paused: bool = env.storage().instance().get(&DataKey::Paused).unwrap_or(false);
        if paused {
            return Err(Error::ContractPaused);
        }
        Ok(())
    }
}
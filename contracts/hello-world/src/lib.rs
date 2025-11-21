#![no_std]
use soroban_sdk::{
    contract, contractimpl, contracttype, contracterror, token, Address, Env, String
};

// ============================================
// ERROR DEFINITIONS
// ============================================

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum SubscriptionError {
    AlreadyInitialized = 1,
    NotInitialized = 2,
    Unauthorized = 3,
    PlanNotFound = 4,
    SubscriptionNotFound = 5,
    InvalidPrice = 6,
    PaymentFailed = 7,
}

// ============================================
// DATA STORAGE STRUCTURES
// ============================================

#[contracttype]
#[derive(Clone)]
pub struct Subscription {
    pub user: Address,
    pub plan_id: u32,
    pub expiry_timestamp: u64,
    pub is_active: bool,
}

#[contracttype]
#[derive(Clone)]
pub struct ServicePlan {
    pub plan_id: u32,
    pub name: String,
    pub price: i128,
    pub duration_days: u64,
}

#[contracttype]
pub enum DataKey {
    Admin,
    PaymentToken,
    Subscription(Address),
    Plan(u32),
    PlanCount,
}

// ============================================
// MAIN CONTRACT
// ============================================

#[contract]
pub struct SubscriptionContract;

#[contractimpl]
impl SubscriptionContract {
   
    // ============================================
    // INITIALIZATION
    // ============================================
   
    /// Initialize the contract with admin and payment token
    /// Pattern: INPUT -> VALIDATION -> STATE CHANGE -> OUTPUT
    pub fn initialize(
        env: Env,
        admin: Address,
        payment_token: Address,
    ) -> Result<(), SubscriptionError> {
        // INPUT: admin address and payment token address
       
        // VALIDATION: Check if already initialized
        if env.storage().instance().has(&DataKey::Admin) {
            return Err(SubscriptionError::AlreadyInitialized);
        }
       
        // VALIDATION: Require admin authorization
        admin.require_auth();
       
        // STATE CHANGE: Store admin and payment token
        env.storage().instance().set(&DataKey::Admin, &admin);
        env.storage().instance().set(&DataKey::PaymentToken, &payment_token);
        env.storage().instance().set(&DataKey::PlanCount, &0u32);
       
        // OUTPUT: Success
        Ok(())
    }
   
    // ============================================
    // ADMIN FUNCTIONS - Create Service Plans
    // ============================================
   
    /// Create a new subscription plan
    /// Pattern: INPUT -> VALIDATION -> LOGIC -> STATE CHANGE -> OUTPUT
    pub fn create_plan(
        env: Env,
        name: String,
        price: i128,
        duration_days: u64,
    ) -> Result<u32, SubscriptionError> {
        // INPUT: plan details
       
        // VALIDATION: Only admin can create plans
        let admin: Address = env.storage().instance()
            .get(&DataKey::Admin)
            .ok_or(SubscriptionError::NotInitialized)?;
        admin.require_auth();
       
        // VALIDATION: Price must be positive
        if price <= 0 {
            return Err(SubscriptionError::InvalidPrice);
        }
       
        // LOGIC: Get next plan ID
        let mut plan_count: u32 = env.storage().instance()
            .get(&DataKey::PlanCount)
            .unwrap_or(0);
        plan_count += 1;
       
        // LOGIC: Create plan structure
        let plan = ServicePlan {
            plan_id: plan_count,
            name,
            price,
            duration_days,
        };
       
        // STATE CHANGE: Store the plan
        env.storage().persistent().set(&DataKey::Plan(plan_count), &plan);
        env.storage().instance().set(&DataKey::PlanCount, &plan_count);
       
        // OUTPUT: Return new plan ID
        Ok(plan_count)
    }
   
    // ============================================
    // USER FUNCTIONS - Subscribe to Service
    // ============================================
   
    /// Subscribe to a service plan
    /// Pattern: INPUT -> VALIDATION -> LOGIC -> STATE CHANGE -> OUTPUT
    pub fn subscribe(
        env: Env,
        user: Address,
        plan_id: u32,
    ) -> Result<(), SubscriptionError> {
        // INPUT: user address and plan ID
       
        // VALIDATION: User must authorize
        user.require_auth();
       
        // VALIDATION: Check if plan exists
        let plan: ServicePlan = env.storage().persistent()
            .get(&DataKey::Plan(plan_id))
            .ok_or(SubscriptionError::PlanNotFound)?;
       
        // VALIDATION: Get payment token
        let payment_token: Address = env.storage().instance()
            .get(&DataKey::PaymentToken)
            .ok_or(SubscriptionError::NotInitialized)?;
       
        // VALIDATION: Get admin address for payment
        let admin: Address = env.storage().instance()
            .get(&DataKey::Admin)
            .ok_or(SubscriptionError::NotInitialized)?;
       
        // LOGIC: Calculate expiry timestamp
        let current_time = env.ledger().timestamp();
        let duration_seconds = plan.duration_days * 86400; // days to seconds
        let expiry = current_time + duration_seconds;
       
        // LOGIC: Transfer payment from user to admin
        let token_client = token::Client::new(&env, &payment_token);
        token_client.transfer(&user, &admin, &plan.price);
       
        // LOGIC: Create subscription
        let subscription = Subscription {
            user: user.clone(),
            plan_id,
            expiry_timestamp: expiry,
            is_active: true,
        };
       
        // STATE CHANGE: Store subscription
        env.storage().persistent().set(&DataKey::Subscription(user), &subscription);
       
        // OUTPUT: Success
        Ok(())
    }
   
    // ============================================
    // QUERY FUNCTIONS - Check Subscription Status
    // ============================================
   
    /// Check if user has active subscription
    /// Pattern: INPUT -> VALIDATION -> LOGIC -> OUTPUT
    pub fn is_subscribed(env: Env, user: Address) -> bool {
        // INPUT: user address
       
        // VALIDATION & LOGIC: Get subscription if exists
        if let Some(sub) = env.storage().persistent()
            .get::<DataKey, Subscription>(&DataKey::Subscription(user)) {
           
            // LOGIC: Check if active and not expired
            let current_time = env.ledger().timestamp();
            sub.is_active && sub.expiry_timestamp > current_time
        } else {
            // OUTPUT: No subscription found
            false
        }
    }
   
    /// Get subscription details
    pub fn get_subscription(
        env: Env,
        user: Address,
    ) -> Result<Subscription, SubscriptionError> {
        env.storage().persistent()
            .get(&DataKey::Subscription(user))
            .ok_or(SubscriptionError::SubscriptionNotFound)
    }
   
    /// Get plan details
    pub fn get_plan(env: Env, plan_id: u32) -> Result<ServicePlan, SubscriptionError> {
        env.storage().persistent()
            .get(&DataKey::Plan(plan_id))
            .ok_or(SubscriptionError::PlanNotFound)
    }
   
    // ============================================
    // ADMIN FUNCTIONS - Cancel Subscription
    // ============================================
   
    /// Cancel a user's subscription (admin only)
    pub fn cancel_subscription(
        env: Env,
        user: Address,
    ) -> Result<(), SubscriptionError> {
        // VALIDATION: Only admin
        let admin: Address = env.storage().instance()
            .get(&DataKey::Admin)
            .ok_or(SubscriptionError::NotInitialized)?;
        admin.require_auth();
       
        // STATE CHANGE: Remove subscription
        env.storage().persistent().remove(&DataKey::Subscription(user));
       
        Ok(())
    }
}
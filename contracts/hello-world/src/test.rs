#![cfg(test)]
use super::*;
use soroban_sdk::{testutils::Address as _, Address, Env, String};

#[test]
fn test_subscription_flow() {
    let env = Env::default();
    let contract_id = env.register_contract(None, SubscriptionContract);
    let client = SubscriptionContractClient::new(&env, &contract_id);
   
    // Create test accounts
    let admin = Address::generate(&env);
    let user = Address::generate(&env);
    let token = Address::generate(&env);
   
    // Mock auth
    env.mock_all_auths();
   
    // Initialize contract
    client.initialize(&admin, &token);
   
    // Create a plan
    let plan_id = client.create_plan(
        &String::from_str(&env, "Premium"),
        &1000,
        &30
    );
   
    assert_eq!(plan_id, 1);
   
    // Subscribe
    client.subscribe(&user, &plan_id);
   
    // Check subscription
    assert!(client.is_subscribed(&user));
}
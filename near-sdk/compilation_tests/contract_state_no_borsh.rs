use near_sdk::near;

#[near(contract_state, serializers = [json])]
struct Contract {}

#[near]
impl Contract {
    pub fn anything() {}
}

fn main() {}

use charms_sdk::data::{charm_values, check, App, Data, Transaction, NFT};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EscrowState {
    pub client_pubkey: String,
    pub freelancer_pubkey: String,
    pub amount_sats: u64,
    pub deadline: u64,
    pub submitted: bool,
}

pub fn app_contract(app: &App, tx: &Transaction, _x: &Data, _w: &Data) -> bool {
    // This contract only works for NFT-based escrow
    check!(app.tag == NFT);

    // Extract escrow state from inputs
    let mut inputs: Vec<EscrowState> = charm_values(app, tx.ins.iter().map(|(_, o)| o))
        .filter_map(|d| d.value::<EscrowState>().ok())
        .collect();

    check!(inputs.len() == 1);
    let state = inputs.pop().unwrap();

    // Extract escrow state from outputs
    let outputs: Vec<EscrowState> = charm_values(app, tx.outs.iter())
        .filter_map(|d| d.value::<EscrowState>().ok())
        .collect();

    // -------------------------------
    // CASE 1: Submission (state update)
    // -------------------------------
    if !state.submitted && outputs.len() == 1 {
        let out = &outputs[0];

        check!(out.submitted == true);
        check!(out.amount_sats == state.amount_sats);
        check!(out.client_pubkey == state.client_pubkey);
        check!(out.freelancer_pubkey == state.freelancer_pubkey);
        check!(out.deadline == state.deadline);

        return true;
    }

    // -------------------------------
    // CASE 2: Settlement (approval)
    // -------------------------------
    if state.submitted && outputs.is_empty() {
        // Funds must be spent (Bitcoin enforces amounts)
        return true;
    }

    // -------------------------------
    // CASE 3: Cancellation (no submit)
    // -------------------------------
    if !state.submitted && outputs.is_empty() {
        return true;
    }

    false
}

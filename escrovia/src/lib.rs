use charms_sdk::data::{
    check,
    App,
    Data,
    Transaction,
    UtxoId,
    B32,
};

use serde::{Deserialize, Serialize};

use sha2::{Digest, Sha256};

use std::str::FromStr;


#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Escrow {
    pub escrow_utxo: String,

    pub client_address: String,
    pub freelancer_address: String,
    pub platform_address: String,

    pub total_amount: u64,
    pub platform_fee: u64,
    pub client_refund: u64,
    pub freelancer_paid: u64,

    pub submitted: bool,
    pub approved: bool, 
    pub cancelled: bool,

    pub deadline_passed: bool 
}

pub fn app_contract(app: &App, tx: &Transaction, x: &Data, w: &Data) -> bool {
    let empty = Data::empty();
    // assert_eq!(x, &empty);

    let escrow: Escrow = w.value().unwrap();

    verify_escrow_identity(app, &escrow);
    verify_escrow_utxo(tx, &escrow);
    verify_invariant(tx, &escrow);

    if escrow.approved && !escrow.cancelled {
        //submitted, approved and within deadline
        release_funds(tx, &escrow)
    }else if !escrow.submitted && past_deadline(&escrow) {
        // work was never submitted until the deadline
        refund_client_fully(tx, &escrow)
    } else if escrow.cancelled && !past_deadline(&escrow){
        // work was never submitted, cancelled before the deadline
        refund_client_fully(tx, &escrow)
    } else if escrow.cancelled && past_deadline(&escrow){
        // work was submitted but did not get approved and got cancelled
        refund_client(tx, &escrow)
    } else if !escrow.approved && !escrow.cancelled && past_deadline(&escrow) {
        split_client_never_responds(tx, &escrow)
    }
    else {
        false
    }

}

fn past_deadline(escrow: &Escrow) -> bool {
    escrow.deadline_passed
}


//case 1 : work approved before deadline
fn release_funds(tx: &Transaction, escrow: &Escrow) -> bool {
    let mut freelancer_paid = false;
    let mut platform_paid = false;

    for(_utxo, out_data) in tx.outs.iter() {
        let out_amount = out_data.value().ok().unwrap();
        let out_addr = out_data.address().unwrap_or_default();

        if out_addr == escrow.freelancer_address && out_amount == escrow.freelancer_paid {
            freelancer_paid = true;
        }

        if out_addr == escrow.platform_address && out_amount == escrow.platform_fee {
            platform_paid = true;
        }
    }

    check!(freelancer_paid && platform_paid);

    true

}

//case 2: client cancels before any submission (10% platform fee and refund to the client)
//case 3: refund client when work is not submitted past the deadline
//follow case 2
fn refund_client(tx: &Transaction, escrow: &Escrow) -> bool {
    let mut client_refunded = false;
    let mut platform_paid = false;

    for (_utxo, out_data) in tx.outs.iter() {
        let out_amount = out_data.value().ok().unwrap();
        let out_addr = out_data.address().unwrap_or_default();

        if out_addr == escrow.client_address && out_amount == escrow.client_refund {
            client_refunded = true;
        }

        if out_addr == escrow.platform_address && out_amount == escrow.platform_fee {
            platform_paid = true;
        }
        
    }
    check!(client_refunded && platform_paid);
    true
}

//case 4: freelancer does not respond anytime till the deadline
// never submits

fn refund_client_fully(tx: &Transaction, escrow: &Escrow) -> bool {
    let mut client_refunded = false;

    for(_utxo, out_data) in tx.outs.iter() {
        let out_amount = out_data.value().ok().unwrap();
        let out_addr = out_data.address().unwrap_or_default();

        if out_addr == escrow.client_address && out_amount == escrow.total_amount {
            client_refunded = true;
        }


        
    }
    check!(client_refunded);
    true
}


//case 5: client does not respond till the deadline
fn split_client_never_responds(tx:&Transaction, escrow: &Escrow) -> bool{
    let mut freelancer_paid = false;
    let mut platform_paid = false;
    let mut client_refunded = false;

    for(_utxo, out_data) in tx.outs.iter() {
        let out_amount = out_data.value().ok().unwrap();
        let out_addr = out_data.address().unwrap_or_default();

        if out_addr == escrow.client_address && out_amount == escrow.client_refund {
            client_refunded = true;
        }
        if out_addr == escrow.freelancer_address && out_amount == escrow.freelancer_paid {
            freelancer_paid = true;
        }
        if out_addr == escrow.platform_address && out_amount == escrow.platform_fee {
            platform_paid = true;
        }

        
    }
    check!(client_refunded && freelancer_paid && platform_paid);
    true
}

//Security functions

fn verify_invariant(tx: &Transaction, escrow: &Escrow) {
    let mut total_out = 0u64;

    for (_utxo, out) in tx.outs.iter() {
        if let Ok(amount) = out.value() {
            let addr = out.address().unwrap_or_default();

            if addr == escrow.client_address
                || addr == escrow.freelancer_address
                || addr == escrow.platform_address
            {
                total_out += amount;
            }
        }
    }

    check!(total_out == escrow.total_amount);
}


fn verify_escrow_identity(app: &App, escrow: &Escrow) {
    check!(hash_escrow(escrow) == app.identity);
}

fn verify_escrow_utxo(tx: &Transaction, escrow: &Escrow) {
    let escrow_utxo = UtxoId::from_str(&escrow.escrow_utxo)
        .expect("invalid utxo id");

    check!(
        tx.ins.iter().any(|(utxo_id, _)| utxo_id == &escrow_utxo)
    );
}

fn hash_escrow(data: &Escrow) -> B32 {
    let bytes = serde_json::to_vec(data).expect("escrow serialize");
    let digest = Sha256::digest(&bytes);
    B32(digest.into())
}


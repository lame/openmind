//! What agents and people proposed, and the codes of gift cards.

use openmind_contract::change_sets::{ApplyChanges, GetChangeSet, RefuseChanges};
use openmind_contract::gift_cards::GetGiftCardCode;

use super::super::office::Office;
use super::super::*;
use super::{Case, EVERYONE, Scene, query, staff_command, staff_query};

/// The agent of the tests for Eve has the fifth grant. The first is of another agent of hers.
const PROPOSALS_AND_CARDS: &str = r#"
INSERT INTO people (person_id, given_name, family_name, state, created_at, updated_at) VALUES
  ('per_00000000050000000000000000', 'Eve', 'Hill', 'active', 0, 0),
  ('per_00000000060000000000000000', 'Flo', 'Ives', 'active', 0, 0),
  ('per_00000000070000000000000000', 'Gus', 'Hill', 'active', 0, 0);
INSERT INTO products (product_id, merchant_id, kind, copy_json, terms_json, digital, on_sale,
  version)
VALUES ('prd_00000000010000000000000000', 'mer_00000000010000000000000000', 'gift_card',
  '{"en":{"name":"Gift card"}}', '{"type":"gift_card"}', 'none', 0, 1);
INSERT INTO api_clients VALUES ('app', 'Helper', 'registered', '[]',
  'per_00000000010000000000000000', 0, NULL);
INSERT INTO api_grants VALUES
  ('grt_00000000050000000000000000', 'app', 'per_00000000050000000000000000', '[]',
    1, NULL, 0, NULL, 99999999999999, NULL),
  ('grt_00000000010000000000000000', 'app', 'per_00000000050000000000000000', '[]',
    1, NULL, 0, NULL, 99999999999999, NULL);
INSERT INTO change_sets (change_set_id, title, api_grant_id, person_id, changes_json,
  previews_json, needs_person, state, created_at, expires_at) VALUES
  ('chg_00000000010000000000000000', 'A tag', NULL, 'per_00000000050000000000000000',
    '[]', '[]', 0, 'open', 0, 99999999999999),
  ('chg_00000000020000000000000000', 'A tag', NULL, 'per_00000000020000000000000000',
    '[]', '[]', 0, 'open', 0, 99999999999999),
  ('chg_00000000030000000000000000', 'A tag', 'grt_00000000050000000000000000',
    'per_00000000050000000000000000', '[]', '[]', 0, 'open', 0, 99999999999999),
  ('chg_00000000040000000000000000', 'A tag', 'grt_00000000050000000000000000',
    'per_00000000050000000000000000', '[]', '[]', 1, 'open', 0, 99999999999999),
  ('chg_00000000050000000000000000', 'A tag', 'grt_00000000010000000000000000',
    'per_00000000050000000000000000', '[]', '[]', 0, 'open', 0, 99999999999999);
INSERT INTO orders (order_id, number, merchant_id, studio_id, buyer_id, channel, state, currency,
  subtotal_cents, discount_cents, tax_cents, tip_cents, total_cents, created_at, paid_at, version)
VALUES
  ('ord_00000000010000000000000000', 1, 'mer_00000000010000000000000000',
    'stu_00000000010000000000000000', 'per_00000000050000000000000000', 'web', 'paid',
    'USD', 5000, 0, 0, 0, 5000, 0, 0, 1),
  ('ord_00000000020000000000000000', 2, 'mer_00000000010000000000000000',
    'stu_00000000010000000000000000', 'per_00000000020000000000000000', 'desk', 'paid',
    'USD', 5000, 0, 0, 0, 5000, 0, 0, 1);
INSERT INTO order_lines (order_line_id, order_id, product_id, quantity, unit_cents,
  discount_cents, tax_cents, total_cents, fulfil_json)
VALUES
  ('oln_00000000010000000000000000', 'ord_00000000010000000000000000',
    'prd_00000000010000000000000000', 1, 5000, 0, 0, 5000, '{"type":"gift_card"}'),
  ('oln_00000000020000000000000000', 'ord_00000000020000000000000000',
    'prd_00000000010000000000000000', 1, 5000, 0, 0, 5000, '{"type":"gift_card"}');
INSERT INTO gift_cards (gift_card_id, merchant_id, order_line_id, code_hash, code_sealed,
  amount_cents, last_day, state, created_at)
VALUES
  ('gft_00000000010000000000000000', 'mer_00000000010000000000000000',
    'oln_00000000010000000000000000', 'hash-one', 'sealed-one', 5000, NULL, 'active', 0),
  ('gft_00000000020000000000000000', 'mer_00000000010000000000000000',
    'oln_00000000020000000000000000', 'hash-two', 'sealed-two', 5000, NULL, 'active', 0);"#;

/// Change sets of people and agents, and a card bought on the web and one sold at the desk.
pub fn scene() -> Scene {
    let office = Office::open();
    office.studio.script(PROPOSALS_AND_CARDS);
    let mut cases = change_sets();
    cases.extend(gift_cards());
    Scene {
        office,
        cases,
        strength: Strength::Usual,
        who: EVERYONE,
    }
}

fn change_sets() -> Vec<Case> {
    let mut cases = Vec::new();
    for number in 1..=5 {
        cases.push(staff_query(&GetChangeSet {
            change_set_id: id(number),
        }));
        cases.push(staff_command(&ApplyChanges {
            change_set_id: id(number),
            preview_hash: "wrong".to_owned(),
        }));
        cases.push(staff_command(&RefuseChanges {
            change_set_id: id(number),
        }));
    }
    cases
}

fn gift_cards() -> Vec<Case> {
    let mut cases = Vec::new();
    for number in [1, 2] {
        cases.push(query(&GetGiftCardCode {
            gift_card_id: id(number),
        }));
    }
    cases
}

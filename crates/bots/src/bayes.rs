//! BAYES.
//!
//! The name suggests opponent modelling: update beliefs about each opponent's tendencies from
//! every hand seen (`observe`), and adjust to exploit them.
//!
//! # Design
//!
//! - **Idea:** FOLDBOT's tight lists and strong/medium/weak play, adjusted to the main
//!   opponent (the last raiser, or the only one left). Two beliefs per opponent, each
//!   starting from a prior and moving towards what's been seen: how loose they are
//!   preflop, and how often they fold to a bet after the flop. First in, it also opens
//!   `OPEN_EXTRA` (AJo, ATs, KQo, KJs), which it won't call a raise with. Preflop it
//!   calls loose raisers with more hands, folds playables to tight ones, and from the big
//!   blind defends `BB_DEFEND` against small raises from anyone but a tight player.
//!   Postflop it bluffs only players who fold a lot, and bets bigger for value into
//!   players who rarely fold.
//! - **Reads from `PlayerView`:** hole cards, board, pot, amount to call, current bet,
//!   raises this street, every seat's name and status, and the hand's action history.
//! - **Remembers between hands (`observe`):** per opponent name: hands dealt, hands
//!   played and raised preflop, bets faced after the flop, and folds to them.
//! - **Parameters to tune:** the priors (`prior_strength` 10, `prior_fold_rate` 0.4,
//!   `prior_looseness` 0.25), the type thresholds (loose above 0.40, tight below 0.15,
//!   folder above 0.5, caller below 0.3), `open_size_bb` (2.5), `reraise_multiple` (3),
//!   `bet_fraction` (0.66), `big_bet_fraction` (1.0), `max_call_fraction` (0.3),
//!   `bb_defend_max_bb` (3), and the five hand lists.
//! - **Expected result:** +241.3 BB/100 against `check_call` (5,000 heads-up hands; it
//!   never folds, so BAYES never bluffs it). Mid-table in the 8-bot table (-6.9 BB/100
//!   over 50 seeds); defending the big blind helped a little (+3.8 to +6.8 over 20 seeds).

use std::collections::HashMap;

use engine::log::HandLog;
use engine::state::{Action, PlayerStatus, Street};
use engine::view::PlayerView;
use rand::rngs::StdRng;
use rand::SeedableRng;

use crate::{kit, Bot};

/// Hands it always raises and re-raises (the same as FOLDBOT's).
const PREMIUM: &[&str] = &["AA", "KK", "QQ", "JJ", "AKs", "AKo"];
/// Hands it opens, and calls one raise with unless the raiser is tight.
const PLAYABLE: &[&str] = &["TT", "99", "88", "AQs", "AQo", "AJs", "KQs"];
/// Extra hands it opens when nobody has raised (not good enough to call a raise).
const OPEN_EXTRA: &[&str] = &["AJo", "ATs", "KQo", "KJs"];
/// Extra hands it calls a raise with when the raiser is loose.
#[rustfmt::skip]
const LOOSE_EXTRA: &[&str] = &[
    "77", "66", "55", "44", "33", "22",
    "ATs", "KJs", "QJs", "JTs", "AJo",
];

/// Also called from the big blind against one small raise from anyone but a tight
/// player: the blind already in makes the price good.
#[rustfmt::skip]
const BB_DEFEND: &[&str] = &[
    "A9s", "A8s", "A5s", "A4s", "KTs", "QTs", "T9s", "98s", "87s",
    "ATo", "KJo", "QJo",
];

/// What BAYES has seen one opponent do, counted in `observe`.
#[derive(Clone, Debug, Default)]
struct OpponentStats {
    hands: u32,          // hands this opponent was dealt in
    played_preflop: u32, // hands they put chips in voluntarily (called or raised)
    #[allow(dead_code)] // counted, not yet used by the strategy
    raised_preflop: u32, // hands they raised preflop
    faced_bet: u32,      // times they faced a bet after the flop
    folded_to_bet: u32,  // ...and folded
}

pub struct Bayes {
    #[allow(dead_code)] // unused until the strategy needs randomness
    rng: StdRng, // seeded per seat by the runner

    // What it knows
    seat: Option<usize>,                       // own seat, learned in decide
    opponents: HashMap<String, OpponentStats>, // by player name (stable across hands)

    // Beliefs before any data
    prior_strength: f64,  // how many pretend hands the prior is worth
    prior_fold_rate: f64, // assumed fold-to-bet rate with no data
    prior_looseness: f64, // assumed share of hands played, with no data

    // Opponent types
    loose_above: f64,  // looseness above which a raiser counts as loose
    tight_below: f64,  // looseness below which a raiser counts as tight
    folder_above: f64, // fold rate above which it bluffs them
    caller_below: f64, // fold rate below which it bets bigger for value

    // Sizes
    open_size_bb: f64,      // preflop open size, in big blinds
    reraise_multiple: f64,  // re-raise size, as a multiple of the raise faced
    bet_fraction: f64,      // postflop bet and bluff size, as a fraction of the pot
    bb_defend_max_bb: f64,  // the big blind defends against raises up to this
    big_bet_fraction: f64,  // value bet size against callers
    max_call_fraction: f64, // largest medium-hand call, as a share of the pot
}

impl Bayes {
    pub fn new(seed: u64) -> Self {
        Self {
            rng: StdRng::seed_from_u64(seed),
            seat: None,
            opponents: HashMap::new(),
            prior_strength: 10.0,
            prior_fold_rate: 0.4,
            prior_looseness: 0.25,
            loose_above: 0.40,
            tight_below: 0.15,
            folder_above: 0.5,
            caller_below: 0.3,
            open_size_bb: 2.5,
            reraise_multiple: 3.0,
            bet_fraction: 0.66,
            bb_defend_max_bb: 3.0,
            big_bet_fraction: 1.0,
            max_call_fraction: 0.3,
        }
    }
}

impl Bayes {
    /// Belief about how often `name` folds to a bet after the flop.
    ///
    /// Starts at the prior (`prior_fold_rate`, worth `prior_strength` pretend bets) and
    /// moves towards what's actually been seen as data comes in:
    /// `(folded_to_bet + prior_fold_rate × prior_strength) / (faced_bet + prior_strength)`.
    fn fold_rate(&self, name: &str) -> f64 {
        let Some(stats) = self.opponents.get(name) else {
            return self.prior_fold_rate; // never seen them: use the guess
        };
        let folds = stats.folded_to_bet as f64 + self.prior_fold_rate * self.prior_strength;
        let bets = stats.faced_bet as f64 + self.prior_strength;
        folds / bets
    }

    /// Belief about the share of hands `name` plays voluntarily preflop (called or
    /// raised), starting from the prior and moving towards what's been seen.
    fn looseness(&self, name: &str) -> f64 {
        let Some(stats) = self.opponents.get(name) else {
            return self.prior_looseness; // never seen them: use the guess
        };
        let played = stats.played_preflop as f64 + self.prior_looseness * self.prior_strength;
        let hands = stats.hands as f64 + self.prior_strength;
        played / hands
    }

    /// The opponent to adjust to: the last opponent to bet or raise this hand, or
    /// otherwise the only opponent still in it. `None` when there's no clear one.
    fn main_opponent<'a>(&self, view: &'a PlayerView) -> Option<&'a str> {
        // Opponents still in the hand (not folded or busted).
        let still_in = |seat: usize| {
            view.seats.iter().find(|s| {
                s.seat == seat
                    && s.seat != view.seat
                    && matches!(s.status, PlayerStatus::Active | PlayerStatus::AllIn)
            })
        };

        // 1. The latest bet or raise by an opponent who's still in.
        let last_raiser = view
            .history
            .iter()
            .rev() // newest first
            .filter(|a| matches!(a.action, Action::Raise { .. }))
            .find_map(|a| still_in(a.seat));
        if let Some(opponent) = last_raiser {
            return Some(opponent.name.as_str());
        }

        // 2. Nobody has raised: the only opponent left, if there's just one.
        let mut left = view.seats.iter().filter_map(|s| still_in(s.seat));
        match (left.next(), left.next()) {
            (Some(only), None) => Some(only.name.as_str()),
            _ => None, // 3. several opponents and no raiser: no clear one
        }
    }

    /// Preflop: the hand lists, adjusted to how loose the raiser is.
    fn preflop(&mut self, view: &PlayerView, notes: &mut Vec<String>) -> Action {
        // FOLDBOT-style lists, adjusted to the raiser: call more against loose players
        // (their raises are often weak), fold more against tight ones (they have it).

        // What do I have, and what's happened so far?
        let hand_name = kit::preflop_key(view.hole_cards); // e.g. "AKs"
        let hand = hand_name.as_str();
        let raises = kit::raises_this_street(view); // 0 = nobody has raised yet
        let open_to = (self.open_size_bb * view.blinds.big as f64) as u64; // 2.5 × 100 = 250
        let reraise_to = (self.reraise_multiple * view.current_bet as f64) as u64; // 3 × the raise

        // Who am I up against, and how loose are they? No clear opponent: the prior.
        let opponent = self.main_opponent(view);
        let loose = opponent
            .map(|n| self.looseness(n))
            .unwrap_or(self.prior_looseness);
        let is_loose = loose > self.loose_above; // plays lots of hands: raises are often weak
        let is_tight = loose < self.tight_below; // plays few hands: a raise means a strong hand

        let playable = PLAYABLE.contains(&hand);
        let loose_extra = LOOSE_EXTRA.contains(&hand);

        let opens = PREMIUM.contains(&hand) || playable || OPEN_EXTRA.contains(&hand);
        let (label, action) = if raises == 0 && opens {
            // First in with a good hand: open.
            ("open", kit::raise_to(view, open_to))
        } else if raises == 0 {
            // First in with anything else: check (big blind) or fold.
            ("not in range", kit::check_or_fold(view))
        } else if PREMIUM.contains(&hand) {
            // Facing any raise with a premium: re-raise.
            ("premium", kit::raise_to(view, reraise_to))
        } else if raises == 1 && is_loose && (playable || loose_extra) {
            // Loose raiser: call with more hands.
            ("loose raiser, call", kit::check_or_call(view))
        } else if raises == 1 && !is_tight && playable {
            // Normal raiser: call the usual playable hands.
            ("call", kit::check_or_call(view))
        } else if raises == 1
            && !is_tight
            && kit::in_big_blind(view)
            && view.current_bet as f64 <= self.bb_defend_max_bb * view.blinds.big as f64
            && (BB_DEFEND.contains(&hand) || loose_extra)
        {
            // Big blind against a small raise: the price is good.
            ("defend the big blind", kit::check_or_call(view))
        } else if raises == 1 && is_tight && playable {
            // Tight raiser: they probably have it, so fold.
            ("tight raiser, fold", kit::check_or_fold(view))
        } else {
            // Too many raises, or not in range: fold.
            ("fold", kit::check_or_fold(view))
        };

        let did = kit::describe(action);
        let name = opponent.unwrap_or("nobody");
        notes.push(format!(
            "{hand_name} vs {name} (loose {loose:.2}), {raises} raises: {label}, {did}"
        ));
        action
    }

    /// After the flop: hand strength, adjusted to how often the opponent folds.
    fn postflop(&mut self, view: &PlayerView, notes: &mut Vec<String>) -> Action {
        // FOLDBOT's strong/medium/weak play, adjusted to how often the main opponent
        // folds to bets: bluff players who fold a lot, bet bigger into ones who don't.

        // Who am I up against, and how often do they fold? No clear opponent: the prior.
        let opponent = self.main_opponent(view);
        let folds = opponent
            .map(|n| self.fold_rate(n))
            .unwrap_or(self.prior_fold_rate);
        let is_folder = folds > self.folder_above; // folds a lot: bluff them
        let is_caller = folds < self.caller_below; // rarely folds: never bluff, bet big for value
        let nobody_bet = view.to_call == 0;

        let (label, action) = match kit::strength(view) {
            kit::Strength::Strong => {
                if nobody_bet {
                    // Value bet: bigger against callers, who pay anyway.
                    let size = if is_caller {
                        self.big_bet_fraction
                    } else {
                        self.bet_fraction
                    };
                    ("strong, bet", kit::raise_pot_fraction(view, size))
                } else {
                    ("strong, call", kit::check_or_call(view))
                }
            }
            kit::Strength::Medium => {
                // Keep the pot small: check, and only pay for cheap bets.
                if nobody_bet {
                    ("medium, check", kit::check_or_call(view))
                } else if kit::pot_odds(view) <= self.max_call_fraction {
                    ("medium, cheap call", kit::check_or_call(view))
                } else {
                    ("medium, fold", kit::check_or_fold(view))
                }
            }
            kit::Strength::Weak => {
                // Bluff only opponents the data says fold a lot.
                if nobody_bet && is_folder {
                    let bluff = kit::raise_pot_fraction(view, self.bet_fraction);
                    ("weak, bluff", bluff)
                } else {
                    ("weak, give up", kit::check_or_fold(view))
                }
            }
        };

        let did = kit::describe(action);
        let name = opponent.unwrap_or("nobody");
        notes.push(format!("vs {name} (folds {folds:.2}): {label}, {did}"));
        action
    }
}

impl Bot for Bayes {
    fn decide(&mut self, view: &PlayerView, notes: &mut Vec<String>) -> Action {
        self.seat = Some(view.seat);
        if view.board.is_empty() {
            self.preflop(view, notes)
        } else {
            self.postflop(view, notes)
        }
    }

    fn observe(&mut self, log: &HandLog) {
        // Update every opponent's counts from this hand. Two passes over the actions:
        // preflop (per player), then after the flop (in order, tracking bets).

        // Preflop: dealt in, played (called or raised), raised. Blinds are posted, not
        // actions, so they don't count as playing a hand.
        for player in &log.seats {
            if Some(player.seat) == self.seat {
                continue; // skip yourself
            }
            let stats = self.opponents.entry(player.name.clone()).or_default();
            stats.hands += 1;

            // Did they call or raise preflop? Flags so each counts once per hand.
            let mut played = false;
            let mut raised = false;
            for action in &log.actions {
                if action.seat != player.seat || action.street != Street::Preflop {
                    continue; // not this player's preflop action: skip it
                }
                match action.action {
                    Action::Call => played = true,
                    Action::Raise { .. } => {
                        played = true;
                        raised = true;
                    }
                    _ => {} // Fold or Check: nothing to count
                }
            }
            if played {
                stats.played_preflop += 1;
            }
            if raised {
                stats.raised_preflop += 1;
            }
        }

        // After the flop: count who faced a bet, and who folded to it.
        let mut street = Street::Preflop; // which street we're on
        let mut bet_seen = false; // has anyone bet on this street yet?

        for action in &log.actions {
            // New street: reset, nobody has bet yet.
            if action.street != street {
                street = action.street;
                bet_seen = false;
            }
            // Preflop is counted in the loop above.
            if action.street == Street::Preflop {
                continue;
            }
            // An opponent (not you) acting into a bet.
            if bet_seen && Some(action.seat) != self.seat {
                let Some(player) = log.seats.iter().find(|p| p.seat == action.seat) else {
                    continue;
                };
                let stats = self.opponents.entry(player.name.clone()).or_default();
                stats.faced_bet += 1;
                if matches!(action.action, Action::Fold) {
                    stats.folded_to_bet += 1;
                }
            }
            // A bet or raise: everyone acting after this faces a bet.
            if matches!(action.action, Action::Raise { .. }) {
                bet_seen = true;
            }
        }
    }
}

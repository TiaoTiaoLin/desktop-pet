//! Friends come to visit: now and then one of Mochi's critter friends spends
//! the day in the garden, bringing a little gift that fits how it helps on
//! trips. Never on Shelby's days, so the garden doesn't get crowded.

use chrono::NaiveDate;
use rand::Rng;
use serde::{Deserialize, Serialize};

#[allow(unused_imports)]
use super::*;
use crate::season::Season;

/// How likely a friend visits on a day without Shelby.
pub const VISIT_CHANCE: f64 = 0.4;
/// A friend who helps with rare finds brings a rare treasure this often.
const RARE_GIFT_CHANCE: f64 = 0.25;

/// Who visits on a day, decided the first time that day comes up, so it
/// stays the same through restarts.
#[derive(Clone, Serialize, Deserialize, Default, Debug, PartialEq)]
pub struct FriendVisit {
    /// "2026-12-11"; empty before the first day ever checked.
    pub day: String,
    /// The critter visiting, if any.
    pub id: Option<String>,
    /// Its gift was given and Mochi told you.
    pub announced: bool,
}

/// What a visiting friend brings: something that fits how it helps.
pub(super) fn gift(critter: &Critter, rng: &mut impl Rng, season: Option<Season>) -> Loot {
    let treasure = |rng: &mut _, rare| pick_treasure(rng, rare, &[]).unwrap_or(Loot::Berries { count: 2 });
    match critter.bonus {
        Bonus::Treasure(id) => Loot::Treasure { id: id.into() },
        Bonus::Seeds => pick_seed(rng, false, season),
        Bonus::Berries => Loot::Berries { count: 2 },
        Bonus::Lucky => treasure(rng, false),
        Bonus::Rarer => {
            let rare = rng.random_bool(RARE_GIFT_CHANCE);
            treasure(rng, rare)
        }
    }
}

impl Save {
    /// The friend visiting on this day, deciding it if this is the first ask.
    /// Returns whether the save changed, too.
    pub(super) fn visitor(&mut self, date: NaiveDate, rng: &mut impl Rng) -> (Option<&'static Critter>, bool) {
        let day = date.to_string();
        let mut changed = false;
        if self.visit.day != day {
            let friends: Vec<&String> = self.friends.iter().collect();
            let id = (!self.snail_here(date) && !friends.is_empty() && rng.random_bool(VISIT_CHANCE))
                .then(|| friends[rng.random_range(0..friends.len())].clone());
            self.visit = FriendVisit { day, id, announced: false };
            changed = true;
        }
        (self.visit.id.as_deref().and_then(critter_by_id), changed)
    }
}

#[cfg(test)]
mod tests {
    use rand::SeedableRng;
    use rand::rngs::StdRng;

    use super::*;

    fn save(friends: &[&str]) -> Save {
        let mut s: Save = serde_json::from_str("{}").unwrap();
        s.friends = friends.iter().map(|f| f.to_string()).collect();
        // Shelby has been once (its first-ever visit counts as a Shelby day).
        s.shop.day = "2020-01-01".into();
        s
    }

    /// The next day Shelby isn't visiting.
    fn quiet_day(mut d: NaiveDate) -> NaiveDate {
        while snail_visits(d) {
            d = d.succ_opt().unwrap();
        }
        d
    }

    #[test]
    fn only_friends_visit_and_never_with_shelby() {
        let mut rng = StdRng::seed_from_u64(1);
        let mut s = save(&[]);
        let start = NaiveDate::from_ymd_opt(2026, 12, 1).unwrap();
        for i in 0..60 {
            let d = start + chrono::Days::new(i);
            assert!(s.visitor(d, &mut rng).0.is_none(), "no friends yet");
        }
        let mut s = save(&["squirrel", "owl"]);
        let mut visits = 0;
        for i in 0..300 {
            let d = start + chrono::Days::new(i);
            if let Some(c) = s.visitor(d, &mut rng).0 {
                visits += 1;
                assert!(["squirrel", "owl"].contains(&c.id));
                assert!(!snail_visits(d), "Shelby's day");
            }
        }
        // About 40% of the two days in three without Shelby.
        assert!((50..110).contains(&visits), "{visits}");
    }

    #[test]
    fn the_visitor_is_decided_once_a_day() {
        let mut rng = StdRng::seed_from_u64(2);
        let mut s = save(&["squirrel", "owl", "bat", "frog"]);
        let mut d = quiet_day(NaiveDate::from_ymd_opt(2026, 12, 1).unwrap());
        // Find a day someone visits.
        while s.visitor(d, &mut rng).0.is_none() {
            d = quiet_day(d.succ_opt().unwrap());
        }
        let first = s.visitor(d, &mut rng);
        assert!(!first.1, "already decided");
        for _ in 0..20 {
            assert_eq!(s.visitor(d, &mut rng).0.map(|c| c.id), first.0.map(|c| c.id));
        }
        // It survives a save and load.
        let back: Save = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(back.visit, s.visit);
    }

    #[test]
    fn gifts_fit_how_each_friend_helps() {
        let mut rng = StdRng::seed_from_u64(3);
        for c in CRITTERS {
            for _ in 0..30 {
                let g = gift(c, &mut rng, Some(Season::Winter));
                match c.bonus {
                    Bonus::Treasure(id) => assert_eq!(g, Loot::Treasure { id: id.into() }),
                    Bonus::Seeds => assert!(matches!(g, Loot::Seed { .. })),
                    Bonus::Berries => assert_eq!(g, Loot::Berries { count: 2 }),
                    Bonus::Lucky => {
                        let Loot::Treasure { id } = &g else { panic!("{g:?}") };
                        assert!(!treasure_by_id(id).unwrap().rare);
                    }
                    Bonus::Rarer => assert!(matches!(g, Loot::Treasure { .. })),
                }
            }
        }
    }
}
